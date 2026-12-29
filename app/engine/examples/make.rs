//! Makes the ROM, and tells what the window is told, with the time: `make MVC2 CVS2 OUT [FOLDER [RELEASES]]`. With a folder it looks for a newer
//! UMVC2, and keeps it there.

use std::{env, process::ExitCode, sync::atomic::AtomicBool, time::Instant};
use umvc2_naomi_engine::{News, Order, Updates, make};

/// Why something was not used is only in the log.
struct Log;

impl log::Log for Log {
    fn enabled(&self, about: &log::Metadata) -> bool {
        about.target().starts_with("umvc2")
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{}", record.args());
        }
    }
    fn flush(&self) {}
}

fn main() -> ExitCode {
    log::set_logger(&Log).ok();
    log::set_max_level(log::LevelFilter::Info);
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let [mvc2, cvs2, out, updates @ ..] = arguments.as_slice() else {
        eprintln!("make MVC2 CVS2 OUT [FOLDER [RELEASES]]");
        return ExitCode::FAILURE;
    };
    let updates = updates.first().map(|folder| Updates {
        folder: folder.into(),
        releases: updates.get(1).map_or(Updates::GITHUB.into(), |address| address.to_string_lossy().into_owned()),
    });
    let order = Order { mvc2: mvc2.into(), cvs2: cvs2.into(), out: out.into(), updates };
    let start = Instant::now();
    let seconds = || start.elapsed().as_secs_f32();
    let tell = |news: News| match news {
        News::Progress { part, name, share } => {
            println!("{:7.3}  {:5.1} %  {part:?} {}", seconds(), share * 100.0, name.unwrap_or_default());
        }
        News::Portrait { fighter, width, height, .. } => {
            println!("{:7.3}           portrait {fighter}, {width} x {height}", seconds());
        }
    };
    let result = make(&order, &tell, &AtomicBool::new(false));
    println!("{:7.3}  {result:?}", seconds());
    if result.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
