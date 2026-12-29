//! Runs the compiler: cc1, as and ld, which come with the app (toolchain/). They work in a folder of their own, and all names they get are
//! relative to it, so nothing of the computer comes into what they make.

use super::{Trouble, unusable};
use crate::work::Work;
use std::{
    collections::VecDeque,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Mutex, PoisonError},
    thread,
    time::Duration,
};

/// As Capcom's compiler makes calls. The -fno-ipa and -fno-inline options keep every function whole and callable from Capcom's code, and keep
/// GCC from assuming anything about the registers that a function of the ROM leaves alone.
pub const BOARD: &str = "-ml -m4-single-only -mrenesas -mnomacsave -O2 -std=gnu99 -fgnu89-inline -ffreestanding -fwrapv \
    -fno-strict-aliasing -fsigned-char -fno-delete-null-pointer-checks -fno-inline -fno-ipa-ra -fno-ipa-sra -fno-ipa-cp -fno-ipa-icf \
    -fno-ipa-pure-const -fno-ipa-reference -fno-partial-inlining -ffp-contract=off -fno-math-errno -fno-common -fno-toplevel-reorder \
    -ffunction-sections -fdata-sections -fno-builtin -D _STRICT_UNION_ -D __DEV_TYPE_DC__ -D BUILD_DATE=20000225 -D ROM_BOARD=1";

/// For UMVC2's converters, which run in the app (machine.rs): C as on a PC, with the same arithmetic everywhere.
pub const CONVERTERS: &str = "-ml -m4-single -O2 -std=gnu11 -fwrapv -fno-strict-aliasing -fsigned-char -ffp-contract=off -fno-math-errno \
    -fno-common -ffunction-sections -fdata-sections -fno-builtin-fprintf -D FIGHTER_AUDIO_NO_NLSND";

/// How many compilers run at the same time. Each takes up to about 40 MB.
pub const AT_ONCE: usize = 3;

/// With less on the disk, that is why a program has failed.
const FULL: u64 = 1_000_000;

pub struct Tools<'a> {
    /// Where cc1, as and ld are.
    pub programs: PathBuf,
    /// Where they work.
    pub folder: PathBuf,
    pub work: &'a Work<'a>,
}

/// A C file to compile, and what of the work it is.
pub struct Job {
    pub source: String,
    pub out: String,
    pub options: String,
    pub share: f64,
}

impl Tools<'_> {
    /// Compiles all of them to assembly, the largest first.
    pub fn compile(&self, mut jobs: Vec<Job>) -> Result<(), Trouble> {
        let size = |job: &Job| fs::metadata(self.folder.join(&job.source)).map_or(0, |file| file.len());
        jobs.sort_by_cached_key(|job| std::cmp::Reverse(size(job)));
        let jobs = Mutex::new(VecDeque::from(jobs));
        let next = || jobs.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
        let some = || {
            while let Some(job) = next() {
                let name = Path::new(&job.source).file_name().unwrap_or_default().to_string_lossy().into_owned();
                let mut arguments = vec!["-quiet", &job.source, "-quiet", "-dumpbase", &name, "-w", "-nostdinc"];
                arguments.extend(job.options.split_whitespace());
                arguments.extend(["-o", &job.out]);
                self.run("cc1", &arguments)?;
                self.work.advance(job.share);
            }
            Ok(())
        };
        thread::scope(|scope| {
            let threads: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(some)).collect();
            let results = threads.into_iter().map(|thread| thread.join().unwrap_or(Err(Trouble::here("panic"))));
            // all are waited for
            results.collect::<Vec<_>>().into_iter().collect()
        })
    }

    pub fn assemble(&self, source: &str, out: &str) -> Result<(), Trouble> {
        self.run("as", &["-little", "--isa=sh4", source, "-o", out])
    }

    /// Links them by a script. What is asked for goes through a file, as a command on Windows cannot be that long.
    pub fn link(&self, script: &str, options: &[String], out: &str) -> Result<Vec<u8>, Trouble> {
        let list = format!("{out}.options");
        let text = options.join("\n");
        fs::write(self.folder.join(&list), text)?;
        self.run("ld", &["-m", "shlelf", "--gc-sections", "-e", "0", "-T", script, &format!("@{list}"), "-o", out])?;
        Ok(fs::read(self.folder.join(out))?)
    }

    fn run(&self, program: &str, arguments: &[&str]) -> Result<(), Trouble> {
        let messages = tempname(&self.folder);
        let mut command = Command::new(self.programs.join(program).with_extension(std::env::consts::EXE_EXTENSION));
        command.args(arguments).current_dir(&self.folder).env_clear();
        // Windows cannot start a program without this
        command.envs(std::env::var_os("SystemRoot").map(|root| ("SystemRoot", root)));
        command.env("LC_ALL", "C").env("TMPDIR", ".").env("TMP", ".").env("TEMP", ".");
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(File::create(&messages)?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn().map_err(|error| Trouble::here(format!("{program} does not start: {error}")))?;
        let status = self.wait(&mut child)?;
        let said = String::from_utf8_lossy(&fs::read(&messages)?).into_owned();
        fs::remove_file(&messages).ok();
        if status.success() {
            return Ok(());
        }
        if fs4::available_space(&self.folder).is_ok_and(|space| space < FULL) {
            return Err(Trouble::Failed(crate::Failure::Full));
        }
        let mut lines: Vec<_> = said.lines().filter(|line| line.contains("rror") || program != "cc1").collect();
        lines.truncate(3);
        let said = lines.join("; ");
        // it says what is wrong with the source; anything else is the computer's: no memory, or a program that keeps it from running
        if status.code() == Some(1) && !said.is_empty() && !said.contains("memory") {
            Err(unusable(said))
        } else {
            Err(Trouble::here(format!("{program}: {status}. {said}")))
        }
    }

    /// Until it ends, or the work is to stop.
    fn wait(&self, child: &mut Child) -> Result<std::process::ExitStatus, Trouble> {
        let mut pause = 1;
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if let Err(stopped) = self.work.check() {
                child.kill().ok();
                child.wait().ok();
                return Err(stopped.into());
            }
            thread::sleep(Duration::from_millis(pause));
            pause = (2 * pause).min(16);
        }
    }
}

/// A new file for a program's messages.
fn tempname(folder: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    folder.join(format!("messages-{}", NEXT.fetch_add(1, Ordering::Relaxed)))
}

impl From<io::Error> for Trouble {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::Failed(crate::Failure::Full),
            _ => Self::here(error),
        }
    }
}
