//! Makes the whole ROM, stops halfway, and runs into full disks and locked folders.
//!
//! For the ROM it needs the two ROMs: `UMVC2_NAOMI_ROMS=FOLDER cargo test --release`. Without them it only does what goes without.
//! It has a `main` of its own because it starts itself again for the small disk.

mod pretend;

use pretend::{Release, Server, Way};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use umvc2_naomi_engine::{
    Failure, Game, Made, Newer, News, NotIt, NotUsed, Order, Part, Updates, glance, identify, make,
};

const ROMS: &str = "UMVC2_NAOMI_ROMS";
/// The first argument of the test that runs on a small disk of its own.
const SMALL_DISK: &str = "on-a-small-disk";

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args().skip(1).collect();
    if let [sign, folder] = arguments.as_slice()
        && sign == SMALL_DISK
    {
        a_full_disk_is_told_at_once(Path::new(folder));
        return ExitCode::SUCCESS;
    }

    let folder = Folder::new("whole");
    a_locked_folder_is_told_at_once(&folder.0);
    small_disk(&folder.0);
    let Some(roms) = env::var_os(ROMS) else {
        println!("The ROM was NOT made: {ROMS} has to name a folder with the two ROMs.");
        return ExitCode::SUCCESS;
    };
    let order = order(Path::new(&roms), &folder.0);
    the_wrong_rom_is_told(&order);
    it_can_be_stopped(&order);
    the_rom_is_the_one_it_has_to_be(&order);
    a_newer_umvc2_gets_into_the_rom(&order);
    println!("All of it passed.");
    ExitCode::SUCCESS
}

/// An empty folder, on the disk and not in memory, that goes away again.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn files(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).collect()
}

fn order(roms: &Path, folder: &Path) -> Order {
    let find = |game| files(roms).into_iter().find(|file| glance(file) == Ok(game)).expect("both ROMs are there");
    Order { mvc2: find(Game::Mvc2), cvs2: find(Game::Cvs2), out: folder.join("ultimate.bin"), updates: None }
}

fn quietly(order: &Order) -> Result<(), Failure> {
    make(order, &|_| {}, &AtomicBool::new(false)).map(|_| ())
}

/// It is told before the ROMs are looked at, so these need not be any.
fn no_roms(out: PathBuf) -> Order {
    Order { mvc2: "no mvc2".into(), cvs2: "no cvs2".into(), out, updates: None }
}

fn a_locked_folder_is_told_at_once(folder: &Path) {
    assert_eq!(quietly(&no_roms(folder.join("no such folder/ultimate.bin"))), Err(Failure::Locked));
    assert_eq!(quietly(&no_roms(folder.to_owned())), Err(Failure::Locked));
    // it would take the place of one of the two
    let rom = folder.join("mvc2.bin");
    fs::write(&rom, "a ROM").unwrap();
    assert_eq!(quietly(&Order { mvc2: rom.clone(), ..no_roms(rom.clone()) }), Err(Failure::Locked));
    assert_eq!(fs::read(&rom).unwrap(), b"a ROM");
    fs::remove_file(&rom).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = folder.join("locked");
        fs::create_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        // nothing is locked for root
        if fs::write(locked.join("test"), "").is_err() {
            assert_eq!(quietly(&no_roms(locked.join("ultimate.bin"))), Err(Failure::Locked));
        }
        fs::remove_dir_all(&locked).unwrap();
    }
    // with a place to write to, the ROMs are next
    let missing = Err(Failure::Rom(Game::Mvc2, NotIt::Unreadable));
    assert_eq!(quietly(&no_roms(folder.join("ultimate.bin"))), missing);
    assert!(files(folder).is_empty());
}

/// Starts this program again with a disk of 10 MB in the folder, which Linux lets everybody have in a namespace of their own.
fn small_disk(folder: &Path) {
    let script = r#"mount -t tmpfs -o size=10m none "$2" && exec "$0" "$1" "$2""#;
    let mut command = Command::new("unshare");
    command.args(["--user", "--map-root-user", "--mount", "sh", "-c", script]);
    command.arg(env::current_exe().unwrap()).arg(SMALL_DISK).arg(folder);
    let probe = Command::new("unshare").args(["--user", "--map-root-user", "--mount", "true"]).output();
    if probe.is_ok_and(|probe| probe.status.success()) {
        assert!(command.status().unwrap().success());
    } else {
        println!("The full disk was NOT tested: that needs Linux, and namespaces for everybody.");
    }
}

fn a_full_disk_is_told_at_once(folder: &Path) {
    assert_eq!(quietly(&no_roms(folder.join("ultimate.bin"))), Err(Failure::Full));
    assert!(files(folder).is_empty());

    // a newer UMVC2 does not fit either, but the ROM is made somewhere else
    let Some(roms) = env::var_os(ROMS) else { return };
    let server = Server::start(&Release::new("0.3.4"), Way::Whole);
    let updates = Updates { folder: folder.join("updates"), releases: server.address.clone() };
    let other = Folder::new("beside-a-small-disk");
    let order = Order { updates: Some(updates), ..order(Path::new(&roms), &other.0) };
    let newer = Newer { version: "0.3.4".into(), why: NotUsed::Computer };
    assert_eq!(make(&order, &|_| {}, &AtomicBool::new(false)), Ok(Made { umvc2: "0.3.3".into(), newer: Some(newer) }));
    assert_eq!(files(&folder.join("updates")), [folder.join("updates/lock")]);
}

fn the_wrong_rom_is_told(order: &Order) {
    assert_eq!(identify(&order.mvc2), Ok(Game::Mvc2));
    assert_eq!(identify(&order.cvs2), Ok(Game::Cvs2));
    let swapped = Order { mvc2: order.cvs2.clone(), cvs2: order.mvc2.clone(), ..order.clone() };
    let other = NotIt::Other("CAPCOM VS SNK 2".into());
    assert_eq!(quietly(&swapped), Err(Failure::Rom(Game::Mvc2, other)));
}

/// In every part of the work, and what was there before stays.
fn it_can_be_stopped(order: &Order) {
    fs::write(&order.out, "from before").unwrap();
    for at in [Part::Reading, Part::Fighters, Part::Stages, Part::Sounds, Part::Writing] {
        let stop = AtomicBool::new(false);
        let since = Mutex::new(None);
        let tell = |news: News| {
            if matches!(news, News::Progress { part, .. } if part == at) {
                since.lock().unwrap().get_or_insert_with(Instant::now);
                stop.store(true, Ordering::Relaxed);
            }
        };
        assert_eq!(make(order, &tell, &stop), Err(Failure::Stopped), "{at:?}");
        let took = since.lock().unwrap().expect("it was stopped").elapsed();
        println!("Stopped in {at:?} after {took:?}");
        assert!(took < Duration::from_secs(1));
        assert_eq!(files(order.out.parent().unwrap()), [&*order.out]);
        assert_eq!(fs::read(&order.out).unwrap(), b"from before");
    }
}

fn the_rom_is_the_one_it_has_to_be(order: &Order) {
    let news = Mutex::new(Vec::new());
    assert_eq!(
        make(order, &|new| news.lock().unwrap().push(new), &AtomicBool::new(false)),
        Ok(Made { umvc2: "0.3.3".into(), newer: None })
    );
    assert_eq!(sum(&order.out), expected());
    assert_eq!(files(order.out.parent().unwrap()), [&*order.out]);
    assert_eq!(glance(&order.out), Err(NotIt::Ultimate));

    let news = news.into_inner().unwrap();
    let place = |wanted: &dyn Fn(&News) -> bool| news.iter().position(wanted).expect("it is told");
    let first = |wanted| place(&|new| matches!(new, News::Progress { part, .. } if *part == wanted));
    for wanted in 0..4 {
        let portrait = place(&|new| matches!(new, News::Portrait { fighter, .. } if *fighter == wanted));
        assert!(portrait < first(Part::Stages) && portrait < first(Part::Sounds));
        let News::Portrait { width, height, rgba, .. } = &news[portrait] else { unreachable!() };
        assert_eq!(rgba.len(), 4 * (width * height) as usize);
        let clear = rgba.iter().skip(3).step_by(4).filter(|opacity| **opacity == 0).count();
        assert!((rgba.len() / 16..rgba.len() / 4).contains(&clear), "a fighter with nothing around");
    }
    assert!(first(Part::Reading) < first(Part::Fighters) && first(Part::Stages) < first(Part::Writing));
    let mut shares =
        news.iter().filter_map(|new| if let News::Progress { share, .. } = new { Some(*share) } else { None });
    assert!(shares.clone().is_sorted() && shares.clone().all(|share| (0.0..=1.0).contains(&share)));
    assert!(shares.next_back().is_some_and(|share| share > 0.99));
}

/// What examples/maintain.rs says about the ROM.
fn expected() -> &'static str {
    let maintaining = include_str!("../examples/maintain.rs");
    maintaining.split("EXPECTED: &str = \"").nth(1).and_then(|rest| rest.split('"').next()).unwrap()
}

fn sum(file: &Path) -> String {
    Sha256::digest(fs::read(file).unwrap()).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn a_newer_umvc2_gets_into_the_rom(order: &Order) {
    let folder = Folder::new("updates");
    let from = |server: &Server| {
        let updates = Updates { folder: folder.0.clone(), releases: server.address.clone() };
        Order { updates: Some(updates), ..order.clone() }
    };
    let make = |order: &Order| {
        let shares = Mutex::new(Vec::new());
        let tell = |new| {
            if let News::Progress { share, .. } = new {
                shares.lock().unwrap().push(share)
            }
        };
        let (since, made) = (Instant::now(), make(order, &tell, &AtomicBool::new(false)).unwrap());
        println!("{made:?} after {:?}", since.elapsed());
        let shares = shares.into_inner().unwrap();
        assert!(shares.is_sorted() && shares.iter().all(|share| (0.0..=1.0).contains(share)));
        assert!(shares.last().is_some_and(|&share| share > 0.98), "{:?}", shares.last());
        assert_eq!(files(order.out.parent().unwrap()), [&*order.out]);
        (made.umvc2, made.newer.map(|newer| (newer.version, newer.why)), sum(&order.out))
    };
    let kept = || fs::read(folder.0.join("umvc2.bin")).ok();

    // the same source makes the very same ROM, whoever has compiled it
    let server = Server::start(&Release::new("0.3.4"), Way::Whole);
    assert_eq!(make(&from(&server)), ("0.3.4".into(), None, expected().into()));
    let first = kept().expect("it is kept");
    assert!(first.len() < 1_000_000);
    // the next time it is there
    assert_eq!(make(&from(&server)), ("0.3.4".into(), None, expected().into()));
    assert_eq!(server.asked(), ["latest", "archive", "latest"]);

    // one number of the balance
    let balance = |version, damage| {
        let file = "ports/port/game/ultimate_powers.c";
        Release::new(version).change(file, ".damage = 12,", &format!(".damage = {damage},"))
    };
    let before = fs::read(&order.out).unwrap();
    let server = Server::start(&balance("0.3.5", 13), Way::Whole);
    let (version, newer, _) = make(&from(&server));
    assert_eq!((&*version, newer), ("0.3.5", None));
    let after = fs::read(&order.out).unwrap();
    let changed: Vec<_> = before.iter().zip(&after).filter(|(before, after)| before != after).collect();
    assert_eq!((before.len(), changed), (after.len(), vec![(&12, &13)]));
    drop((before, after));
    let second = kept().unwrap();
    assert!(second != first, "it has taken the place of the one before");

    // a bad one: the ROM is made with the newest that has worked, which stays
    let rom = sum(&order.out);
    let bad = Release::new("0.3.6").change("src/hit.c", "#include \"player.h\"", "#include \"player.h\"\nint a( ;");
    let server = Server::start(&bad, Way::Whole);
    let not = |why| Some(("0.3.6".into(), why));
    assert_eq!(make(&from(&server)), ("0.3.5".into(), not(NotUsed::Unusable), rom.clone()));
    // one that can be compiled, but does not go with the ROMs: a fighter's file of another size
    let file = "ports/port/sdl/yun.c";
    let bad = Release::new("0.3.7").change(file, "1064096", "9064096");
    let server = Server::start(&bad, Way::Whole);
    let not = Some(("0.3.7".into(), NotUsed::Unusable));
    assert_eq!(make(&from(&server)), ("0.3.5".into(), not, rom.clone()));
    // without internet
    let server = Server::start(&balance("0.3.8", 14), Way::Silent);
    assert_eq!(make(&from(&server)), ("0.3.5".into(), None, rom));
    assert_eq!(kept().unwrap(), second);
    let mut left: Vec<_> = files(&folder.0).iter().map(|file| file.file_name().unwrap().to_owned()).collect();
    left.sort();
    assert_eq!(left, ["lock", "refused", "umvc2.bin"]);
}
