//! Newer versions of UMVC2, good and bad, without any ROM. With the ROMs, tests/whole.rs goes on with some of them.

use super::{Compiled, NotUsed, Problem, Updates, compile};
use crate::{
    News, Part,
    parts::Parts,
    payload::BUILT_IN,
    pretend::{Release, Server, Way, umvc2},
    work::Work,
};
use std::{
    fs,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError, atomic::AtomicBool},
    time::{Duration, Instant},
};

const HAVE: &str = "0.3.3";
const NEW: &str = "0.3.4";

/// A folder for updates of a test's own. Only one test at a time has one, as each runs several compilers.
struct Place {
    updates: Updates,
    _turn: MutexGuard<'static, ()>,
}

impl Place {
    fn new(name: &str, server: &Server) -> Self {
        Self::at(name, &server.address)
    }

    fn at(name: &str, releases: &str) -> Self {
        static TURN: Mutex<()> = Mutex::new(());
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        // the name of a folder, or of a person in Windows, can have anything in it
        let folder = PathBuf::from("../target/Jürgen's updates").join(name);
        fs::remove_dir_all(&folder).ok();
        Self { updates: Updates { folder, releases: releases.to_owned() }, _turn: turn }
    }

    fn compile(&self) -> Result<Option<Compiled>, Problem> {
        self.compile_with(&|_| {}, &AtomicBool::new(false))
    }

    fn compile_with(&self, tell: &(dyn Fn(News) + Sync), stop: &AtomicBool) -> Result<Option<Compiled>, Problem> {
        compile(&self.updates, HAVE, &Work::new(tell, stop))
    }

    /// Why the new version is not used.
    fn problem(&self) -> NotUsed {
        match self.compile() {
            Err(Problem::Not(newer)) => {
                assert_eq!(newer.version, NEW);
                assert_eq!(
                    self.files(),
                    if newer.why == NotUsed::Unusable { vec!["lock", "refused"] } else { vec!["lock"] }
                );
                newer.why
            }
            Err(Problem::Stopped) => panic!("it was stopped"),
            Ok(done) => panic!("{:?}: it was compiled: {}", self.updates.folder, done.is_some()),
        }
    }

    fn files(&self) -> Vec<String> {
        let mut files: Vec<_> = fs::read_dir(&self.updates.folder)
            .map(|entries| entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect())
            .unwrap_or_default();
        files.sort();
        files
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.updates.folder).ok();
    }
}

/// On every system the same comes out of the compiler, to the last byte.
fn is_built_in(payload: &[u8], version: &str) {
    let built_in = Parts::read(BUILT_IN).unwrap();
    let new = Parts::read(payload).unwrap();
    assert_eq!(new.get("version"), Some(version.as_bytes()));
    let parts =
        ["code", "place", "hooks", "symbols", "lettering", "badge", "converters", "fighters"].map(str::to_owned);
    let parts = parts.into_iter().chain((1..=11).map(|stage| format!("stage {stage}")));
    let other: Vec<_> = parts.filter(|part| new.get(part).is_none() || new.get(part) != built_in.get(part)).collect();
    assert!(other.is_empty(), "not the same: {other:?}");
}

#[test]
#[ignore = "needs the internet, and that the latest release is the one that is built in"]
fn the_real_release_compiles() {
    let place = Place::at("real", Updates::GITHUB);
    let (tell, stop) = (|_| {}, AtomicBool::new(false));
    let work = Work::new(&tell, &stop);
    match compile(&place.updates, "0.3.2", &work) {
        Ok(Some(compiled)) if compiled.version == HAVE => is_built_in(&compiled.payload, HAVE),
        // there is a newer one than the built-in one by now
        Ok(Some(compiled)) => println!("{} compiles", compiled.version),
        Err(Problem::Not(newer)) if newer.version != HAVE && newer.why == NotUsed::Unusable => {
            println!("{} does not fit yet", newer.version);
        }
        _ => panic!("not compiled"),
    }
}

#[test]
fn the_same_source_compiles_to_what_is_built_in() {
    let server = Server::start(&Release::new(NEW), Way::Whole);
    let place = Place::new("same", &server);
    let told = Mutex::new(Vec::new());
    let tell = |news| {
        if let News::Progress { part, name, share } = news {
            told.lock().unwrap().push((part, name, share));
        }
    };
    let since = Instant::now();
    let Ok(Some(compiled)) = place.compile_with(&tell, &AtomicBool::new(false)) else { panic!("not compiled") };
    println!("compiled in {:?}", since.elapsed());
    is_built_in(&compiled.payload, NEW);
    let told = told.into_inner().unwrap();
    assert!(told.is_sorted_by_key(|(.., share)| *share));
    let parts = [Part::Asking, Part::Getting, Part::Compiling];
    let first = parts.map(|part| told.iter().position(|(told, ..)| *told == part).expect("it is told"));
    assert!(first.is_sorted());
    assert!(told.iter().all(|(part, name, _)| (*part == Part::Asking) == name.is_none()));

    // it is only kept once the ROM has been made with it, and then it is the only thing there
    assert_eq!(place.files(), ["lock"]);
    let payload = compiled.payload.clone();
    compiled.keep();
    assert_eq!(place.files(), ["lock", "umvc2.bin"]);
    let read = super::Kept::read(&place.updates.folder, HAVE).expect("it is kept");
    assert!(read.ends_with(&payload));
    assert_eq!(server.asked(), ["latest", "archive"]);

    // of no use any more once the program comes with it, or when it is damaged
    assert!(super::Kept::read(&place.updates.folder, NEW).is_none());
    assert_eq!(place.files(), ["lock"]);
    fs::write(place.updates.folder.join("umvc2.bin"), &payload[..5000]).unwrap();
    assert!(super::Kept::read(&place.updates.folder, HAVE).is_none());
    assert_eq!(place.files(), ["lock"]);
}

#[test]
fn nothing_is_downloaded_that_is_not_newer() {
    let server = Server::start(&Release::new(HAVE), Way::Whole);
    let place = Place::new("not-newer", &server);
    assert!(matches!(place.compile(), Ok(None)));
    assert_eq!(server.asked(), ["latest"]);
    assert!(place.files().is_empty(), "not even a folder");
}

#[test]
fn without_internet_it_goes_on_at_once() {
    let server = Server::start(&Release::new(NEW), Way::Silent);
    let mut place = Place::new("offline", &server);
    let since = Instant::now();
    assert!(matches!(place.compile(), Ok(None)));
    assert!(since.elapsed() < Duration::from_secs(5));
    let since = Instant::now();
    for nobody in ["http://127.0.0.1:9/UMVC2", "https://127.0.0.1:9/UMVC2", "http://github.example/UMVC2", ""] {
        place.updates.releases = nobody.into();
        assert!(matches!(place.compile(), Ok(None)), "{nobody}");
    }
    assert!(since.elapsed() < Duration::from_secs(5));
    assert!(place.files().is_empty());
}

#[test]
fn a_bad_download_is_told() {
    for (way, most) in [(Way::CutOff, 3), (Way::Gone, 3), (Way::Stalls, 13)] {
        let server = Server::start(&Release::new(NEW), way);
        let place = Place::new("download", &server);
        let since = Instant::now();
        assert_eq!(place.problem(), NotUsed::Download, "{way:?}");
        assert!(since.elapsed() < Duration::from_secs(most), "{way:?} {:?}", since.elapsed());
    }
}

#[test]
fn a_version_that_cannot_be_used_is_only_tried_once() {
    let hit = "#include \"player.h\"";
    let new = || Release::new(NEW);
    let changes: [(&str, Release, &str); 8] = [
        ("syntax", new().change("src/hit.c", hit, &format!("{hit}\nint broken( ;")), "src/hit.c"),
        ("moved", new().remove("ports/port/sdl/fighter_pack.c"), "fighter_pack"),
        // board/changes/ does not find its place in it
        ("changed", new().change("src/stg_nairobi.c", "uv[1] += dv ;", "uv[1] = uv[1] + dv ;"), "stg_nairobi.c"),
        ("tool", new().put("ports/port/tools/fmac.py", b"# another one".to_vec()), "fmac.py"),
        ("outside", new().change("src/hit.c", hit, &format!("{hit}\n#include \"/etc/hostname\"")), "/etc/hostname"),
        ("large", too_large(), "there is room for"),
        ("fifth", with_a_fifth_fighter(), "eagle"),
        (
            "moved-fighter",
            new().change("ports/port/include/yun_moves.h", "#define PL_YUN 61", "#define PL_YUN 60"),
            "60",
        ),
    ];
    for (name, release, why) in changes {
        let server = Server::start(&release, Way::Whole);
        let place = Place::new(name, &server);
        assert_eq!(place.problem(), NotUsed::Unusable, "{name}");
        let refused = fs::read_to_string(place.updates.folder.join("refused")).unwrap();
        println!("{name}: {}", refused.lines().nth(1).unwrap_or_default());
        assert!(refused.contains(why), "{name}: {refused}");
        assert_eq!(place.problem(), NotUsed::Unusable, "{name}");
        assert_eq!(server.asked(), ["latest", "archive", "latest"], "{name}");
    }
}

/// 400 KB of data that the code uses.
fn too_large() -> Release {
    Release::new(NEW).change(
        "ports/port/game/ultimate_combat.c",
        "void ultimate_reset(void) {",
        "int far_too_much[100000] = { 1 };\nvoid ultimate_reset(void) {\n    far_too_much[7]++;",
    )
}

/// Registered as docs/mods/fighters/README.md of UMVC2 says. It has a copy of Yun's profile, and all of his moves.
fn with_a_fifth_fighter() -> Release {
    let yun = fs::read_to_string(umvc2().join("ports/port/sdl/yun.c")).unwrap();
    let eagle = yun.replace("yun_fighter", "eagle_fighter").replace(".id = PL_YUN", ".id = 60");
    let eagle = eagle.replace(".key = \"yun\", .name = \"YUN\"", ".key = \"eagle\", .name = \"EAGLE\"");
    Release::new(NEW).put("ports/port/sdl/eagle.c", eagle.into_bytes()).change(
        "ports/CMakeLists.txt",
        "set(ULTIMATE_FIGHTERS kyosuke vega yun maki)",
        "set(ULTIMATE_FIGHTERS kyosuke vega yun maki eagle)",
    )
}

#[test]
fn it_can_be_stopped_at_any_time() {
    let server = Server::start(&Release::new(NEW), Way::Whole);
    let stalls = Server::start(&Release::new(NEW), Way::Stalls);
    for (server, at) in [(&server, Part::Asking), (&stalls, Part::Getting), (&server, Part::Compiling)] {
        let place = Place::new("stop", server);
        let (stop, since) = (AtomicBool::new(false), Mutex::new(None));
        let done = std::thread::scope(|scope| {
            let tell = |news| {
                let mut since = since.lock().unwrap();
                if matches!(news, News::Progress { part, .. } if part == at) && since.is_none() {
                    *since = Some(Instant::now());
                }
            };
            scope.spawn(|| {
                while since.lock().unwrap().is_none() {
                    std::thread::sleep(Duration::from_millis(5));
                }
                std::thread::sleep(Duration::from_millis(400) * u32::from(at != Part::Asking));
                *since.lock().unwrap() = Some(Instant::now());
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            });
            place.compile_with(&tell, &stop)
        });
        let took = since.lock().unwrap().unwrap().elapsed();
        assert!(matches!(done, Err(Problem::Stopped)), "{at:?}");
        assert!(took < Duration::from_secs(1), "{at:?}: {took:?}");
        assert!(place.files().iter().all(|file| file == "lock"), "{at:?}: {:?}", place.files());
        println!("stopped in {at:?} after {took:?}");
    }
}

#[test]
fn what_a_crash_leaves_is_removed() {
    let server = Server::start(&Release::new(HAVE), Way::Whole);
    let place = Place::new("crash", &server);
    place.updates.tidy();
    assert!(!place.updates.folder.exists(), "nothing is made for it");
    fs::create_dir_all(place.updates.folder.join("work/kit")).unwrap();
    fs::write(place.updates.folder.join("work/kit/a"), "a").unwrap();
    fs::write(place.updates.folder.join("umvc2.new"), "a").unwrap();
    place.updates.tidy();
    assert_eq!(place.files(), ["lock"]);
}
