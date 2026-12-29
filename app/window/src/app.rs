//! What the app knows, what the person does with it, and what the screens show of that. All of it is on the drawing
//! thread; reading files and making the ROM is done on others, which report back here.

use crate::{ink, opening, pointer, screens::*, words};
use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel,
    winit_030::{
        CustomApplicationHandler, EventResult, WinitWindowAccessor,
        winit::{event::WindowEvent, event_loop::ActiveEventLoop, window::ResizeDirection},
    },
};
use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};
use umvc2_naomi_engine::{Failure, Game, Made, News, NotIt, Order, Part, Updates};

const NAME: &str = "Ultimate_Marvel_vs._Capcom_2.bin";
const BOOTY: &str = "https://crgklr.github.io/booty/";
/// This app's own page.
const HOME: &str = "https://github.com/crgklr/umvc2-naomi";
const GAMES: [Game; 2] = [Game::Mvc2, Game::Cvs2];
/// Files dropped together arrive one by one. After this long there are no more.
const TOGETHER: Duration = Duration::from_millis(60);

/// What does the work. In a development build that can be an actor.
pub trait Maker: Send + Sync {
    fn glance(&self, file: &Path) -> Result<Game, NotIt>;
    fn identify(&self, file: &Path) -> Result<Game, NotIt>;
    fn make(&self, order: &Order, tell: &(dyn Fn(News) + Sync), stop: &AtomicBool) -> Result<Made, Failure>;
    /// The version of this app that is out, if it is newer than this one. It may take a few seconds.
    fn newer_app(&self) -> Option<String>;
}

struct Engine;

impl Maker for Engine {
    fn glance(&self, file: &Path) -> Result<Game, NotIt> {
        umvc2_naomi_engine::glance(file)
    }
    fn identify(&self, file: &Path) -> Result<Game, NotIt> {
        umvc2_naomi_engine::identify(file)
    }
    fn make(&self, order: &Order, tell: &(dyn Fn(News) + Sync), stop: &AtomicBool) -> Result<Made, Failure> {
        umvc2_naomi_engine::make(order, tell, stop)
    }
    fn newer_app(&self) -> Option<String> {
        Updates::newest(HOME, env!("CARGO_PKG_VERSION"))
    }
}

/// One of the two places for a ROM.
#[derive(Debug, Clone, PartialEq)]
enum Place {
    Empty,
    /// It is the right game, and is being checked to the last byte.
    Reading(PathBuf),
    Here(PathBuf),
    Wrong {
        why: NotIt,
        file: String,
    },
}

struct Work {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

pub struct App {
    pub window: Umvc2Naomi,
    maker: Arc<dyn Maker>,
    places: [Place; 2],
    dropped: Vec<PathBuf>,
    hovering: Timer,
    work: Option<Work>,
    portraits: Rc<VecModel<Image>>,
    made: PathBuf,
    /// The version of this app that is out, if it is newer than this one.
    newer: Option<String>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `what` on the app. Slint can call back in the middle of a call; that one waits its turn.
pub fn with_app(what: impl FnOnce(&mut App) + 'static) {
    APP.with(|app| match app.try_borrow_mut() {
        Ok(mut app) => {
            if let Some(app) = app.as_mut() {
                what(app);
            }
        }
        Err(_) => Timer::single_shot(Duration::ZERO, move || with_app(what)),
    });
}

/// The same from another thread. The loop is gone only when the app is closing.
fn tell_app(what: impl FnOnce(&mut App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || with_app(what));
}

/// Where newer versions of UMVC2 come from, and where the newest is kept. `UMVC2_NAOMI_FROM` is another address, for tests.
fn updates() -> Option<Updates> {
    let releases = std::env::var("UMVC2_NAOMI_FROM").unwrap_or_else(|_| Updates::GITHUB.to_owned());
    Some(Updates { folder: dirs::cache_dir()?.join("umvc2-naomi"), releases })
}

/// Slint makes the window right after this, and only from here on is it known what screens there are.
struct Opening;

impl CustomApplicationHandler for Opening {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) -> EventResult {
        if let Some((size, position)) = opening::opening(event_loop) {
            with_app(move |app| {
                app.window.set_opens_width(size.width);
                app.window.set_opens_height(size.height);
                if let Some(position) = position {
                    app.window.window().set_position(position);
                }
            });
        }
        EventResult::Propagate
    }
}

pub fn run() -> anyhow::Result<()> {
    let backend = slint::BackendSelector::new().with_winit_custom_application_handler(Opening);
    // Through X11 on Wayland desktops too: Wayland gives winit no dropped files yet. Without this Slint goes for Wayland.
    #[cfg(target_os = "linux")]
    let backend = if std::env::var_os("DISPLAY").is_some_and(|display| !display.is_empty()) {
        let mut events = slint::winit_030::winit::event_loop::EventLoop::with_user_event();
        slint::winit_030::winit::platform::x11::EventLoopBuilderExtX11::with_x11(&mut events);
        backend.with_winit_event_loop_builder(events)
    } else {
        backend
    };
    backend.select()?;
    // The desktop finds the name and the icon in umvc2-naomi.desktop by this.
    #[cfg(target_os = "linux")]
    slint::set_xdg_app_id("umvc2-naomi")?;
    let window = Umvc2Naomi::new()?;
    window.global::<Frame>().set_own(!cfg!(target_os = "macos"));
    let maker: Arc<dyn Maker> = Arc::new(Engine);
    #[cfg(feature = "dev")]
    let maker = crate::dev::maker().unwrap_or(maker);
    connect(&window);
    APP.with(|app| *app.borrow_mut() = Some(App::new(window.clone_strong(), maker)));
    with_app(|app| app.show_places());
    #[cfg(feature = "dev")]
    crate::dev::play();
    // What a crash has left there takes room for nothing.
    std::thread::spawn(|| updates().inspect(Updates::tidy));
    window.run()?;
    // Closed in the middle of the work: what is half made goes away first.
    if let Some(work) = APP.with(|app| app.borrow_mut().take()).and_then(|app| app.work) {
        work.stop.store(true, Ordering::Relaxed);
        let _ = work.thread.join();
    }
    Ok(())
}

impl App {
    fn new(window: Umvc2Naomi, maker: Arc<dyn Maker>) -> Self {
        let portraits: Rc<VecModel<Image>> = Rc::new(vec![Image::default(); 4].into());
        window.global::<RideView>().set_portraits(portraits.clone().into());
        Self {
            window,
            maker,
            places: [Place::Empty, Place::Empty],
            dropped: Vec::new(),
            hovering: Timer::default(),
            work: None,
            portraits,
            made: PathBuf::new(),
            newer: None,
        }
    }

    // ---- the two places

    /// Files are held over the window, or no longer. The place under the mouse is lit.
    pub fn hover(&mut self, there: bool) {
        if !there {
            self.hovering.stop();
            self.window.global::<DropView>().set_over(-1);
        } else if !self.hovering.running() {
            self.hovering.start(TimerMode::Repeated, Duration::from_millis(30), || {
                with_app(|app| app.window.global::<DropView>().set_over(app.under_mouse().map_or(-1, |n| n as i32)));
            });
        }
    }

    /// Which place the mouse is over: the left half of the window, or the right one.
    fn under_mouse(&self) -> Option<usize> {
        if self.window.get_now() != Screen::Drop {
            return None;
        }
        let (x, _) = self.window.window().with_winit_window(pointer::place)??;
        let width = f64::from(self.window.window().size().width);
        // The spine at the left takes a little of it.
        let spine = 96.0 * f64::from(self.window.window().scale_factor());
        Some(usize::from(x > spine + (width - spine) / 2.0))
    }

    fn drop_one(&mut self, file: PathBuf) {
        if self.dropped.is_empty() {
            Timer::single_shot(TOGETHER, || {
                with_app(|app| {
                    let side = app.under_mouse();
                    app.hover(false);
                    let files = std::mem::take(&mut app.dropped);
                    app.take(files, side);
                });
            });
        }
        self.dropped.push(file);
    }

    /// Each file goes where it belongs, wherever it was dropped. One that belongs nowhere is shown where it was dropped,
    /// or else where something is still missing. Of several for the same place, the one that says the most is shown.
    pub fn take(&mut self, files: Vec<PathBuf>, side: Option<usize>) {
        if self.window.get_now() != Screen::Drop {
            return;
        }
        let files: Vec<PathBuf> = files.into_iter().flat_map(|file| self.in_folder(file)).collect();
        let mut came = [false; 2];
        let mut others = Vec::new();
        for file in files {
            match self.maker.glance(&file) {
                Ok(game) => {
                    came[game as usize] = true;
                    self.check(game, file);
                }
                Err(why) => others.push((why, file)),
            }
        }
        // the first of those that say the same
        others.sort_by_key(|(why, _)| std::cmp::Reverse(why.says()));
        // a copy of a disc is several files, and not all of them can be told: it is one thing that was dropped
        let mut disc = others.iter().any(|(why, _)| matches!(why, NotIt::Dreamcast | NotIt::Disc)).then_some(true);
        others.retain(|(why, _)| match why {
            NotIt::Dreamcast | NotIt::Disc | NotIt::NotNaomi => disc.as_mut().is_none_or(std::mem::take),
            _ => true,
        });
        for (why, file) in others {
            let missing = || (0..2).find(|&at| !came[at] && !matches!(self.places[at], Place::Here(_)));
            let at = match why {
                NotIt::Size(game) | NotIt::Changed(game) => game as usize,
                _ => side.filter(|&at| !came[at]).or_else(missing).unwrap_or(0),
            };
            if !came[at] {
                came[at] = true;
                self.places[at] = Place::Wrong { why, file: called(&file) };
            }
        }
        self.show_places();
    }

    /// A folder stands for the ROMs in it, or else for what says the most about it.
    fn in_folder(&self, file: PathBuf) -> Vec<PathBuf> {
        /// More files are not looked at.
        const MOST: usize = 2000;
        let Ok(inside) = fs::read_dir(&file) else { return vec![file] };
        if self.maker.glance(&file).is_ok() {
            return vec![file];
        }
        let inside = inside.flatten().map(|e| e.path()).filter(|f| f.is_file()).take(MOST);
        let (mut found, mut most) = (Vec::new(), (NotIt::NotNaomi, file));
        for file in inside {
            match self.maker.glance(&file) {
                Ok(_) => found.push(file),
                Err(why) if why.says() > most.0.says() => most = (why, file),
                Err(_) => {}
            }
        }
        if found.is_empty() { vec![most.1] } else { found }
    }

    fn check(&mut self, game: Game, file: PathBuf) {
        let at = game as usize;
        self.places[at] = Place::Reading(file.clone());
        let maker = self.maker.clone();
        std::thread::spawn(move || {
            let found = maker.identify(&file);
            tell_app(move |app| {
                // Another file has taken its place in the meantime, perhaps.
                if app.places[at] == Place::Reading(file.clone()) {
                    app.places[at] = match found {
                        Ok(_) => Place::Here(file),
                        Err(why) => Place::Wrong { why, file: called(&file) },
                    };
                    app.show_places();
                }
            });
        });
    }

    fn show_places(&self) {
        let view = self.window.global::<DropView>();
        let [left, right] = [0, 1].map(|at| {
            let game = GAMES[at];
            let (state, lines, note) = match &self.places[at] {
                Place::Empty => (ZoneState::Empty, words::title(game).to_vec(), "Drop your NAOMI ROM here.".to_owned()),
                Place::Reading(_) => (ZoneState::Reading, words::title(game).to_vec(), "Checking it".to_owned()),
                Place::Here(file) => (ZoneState::Here, words::title(game).to_vec(), called(file)),
                Place::Wrong { why, file } => {
                    let (lines, note) = words::wrong(why, file, game);
                    (ZoneState::Wrong, lines, note)
                }
            };
            ZoneFace { state, lines: strings(&lines), note: note.into() }
        });
        view.set_mvc2(left);
        view.set_cvs2(right);
        view.set_ready(self.places.iter().all(|place| matches!(place, Place::Here(_))));
    }

    // ---- the work

    pub fn ride(&mut self) {
        let [Place::Here(mvc2), Place::Here(cvs2)] = self.places.clone() else { return };
        if self.work.is_some() {
            return;
        }
        for n in 0..self.portraits.row_count() {
            self.portraits.set_row_data(n, Image::default());
        }
        let view = self.window.global::<RideView>();
        view.set_share(0.0);
        view.set_doing(words::doing(Part::Asking, None).into());
        view.set_stopping(false);
        self.window.set_now(Screen::Ride);

        if self.newer.is_none() {
            let maker = self.maker.clone();
            std::thread::spawn(move || {
                let newer = maker.newer_app();
                tell_app(move |app| app.show_newer(newer));
            });
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (maker, stopped) = (self.maker.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            let mut order = Order { out: mvc2.with_file_name(NAME), mvc2, cvs2, updates: updates() };
            let tell = |news| tell_app(move |app| app.news(news));
            let mut done = maker.make(&order, &tell, &stopped);
            // The ROMs may be somewhere that is only for reading.
            if done == Err(Failure::Locked)
                && let Some(downloads) = dirs::download_dir()
            {
                order.out = downloads.join(NAME);
                done = maker.make(&order, &tell, &stopped);
            }
            tell_app(move |app| app.done(done.map(|made| (order.out, made))));
        });
        self.work = Some(Work { stop, thread });
    }

    fn news(&mut self, news: News) {
        let view = self.window.global::<RideView>();
        match news {
            News::Progress { part, name, share } => {
                view.set_share(share);
                view.set_doing(words::doing(part, name.as_deref()).into());
            }
            News::Portrait { fighter, width, height, rgba } => {
                let picture = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&rgba, width, height);
                self.portraits.set_row_data(fighter, Image::from_rgba8(picture));
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(work) = &self.work {
            work.stop.store(true, Ordering::Relaxed);
            self.window.global::<RideView>().set_stopping(true);
        }
    }

    fn show_newer(&mut self, newer: Option<String>) {
        let text = newer.as_ref().map(|version| format!("Get umvc2-naomi {version}")).unwrap_or_default();
        self.window.global::<PageView>().set_newer(text.into());
        self.newer = newer;
    }

    fn done(&mut self, done: Result<(PathBuf, Made), Failure>) {
        self.work = None;
        match done {
            Ok((rom, made)) => {
                let folder = rom.parent().map(called).unwrap_or_default();
                let text = words::made(&folder, &made);
                self.made = rom;
                self.window.global::<PageView>().set_code(NAME.into());
                self.page(PageKind::Done, &["READY", "FOR YOUR", "NAOMI"], &text, "Show me the ROM", "Back");
            }
            Err(Failure::Rom(game, why)) => {
                let Place::Here(file) = &self.places[game as usize] else { return };
                self.places[game as usize] = Place::Wrong { why, file: called(file) };
                self.show_places();
                self.window.set_now(Screen::Drop);
            }
            Err(Failure::Stopped) => self.window.set_now(Screen::Drop),
            Err(failure) => {
                log::error!("{failure:?}");
                let (title, text) = words::trouble(&failure);
                self.window.global::<PageView>().set_code("".into());
                self.page(PageKind::Trouble, &title, &text, "Try again", "Back");
            }
        }
    }

    fn page(&self, kind: PageKind, title: &[&str], text: &str, main: &str, back: &str) {
        let view = self.window.global::<PageView>();
        view.set_kind(kind);
        view.set_title(strings(title));
        view.set_text(text.into());
        view.set_main(main.into());
        view.set_back(back.into());
        self.window.set_now(Screen::Page);
    }

    pub fn about(&self) {
        self.window.global::<PageView>().set_code("".into());
        self.page(PageKind::About, &["ULTIMATE MARVEL VS. CAPCOM 2", "ON A REAL NAOMI"], words::ABOUT, "Back", "");
    }

    fn main_key(&mut self) {
        match self.window.global::<PageView>().get_kind() {
            PageKind::Done => show_file(&self.made),
            PageKind::Trouble => self.ride(),
            PageKind::About => self.back(),
        }
    }

    fn back(&self) {
        if self.window.get_now() == Screen::Page {
            self.window.set_now(Screen::Drop);
        }
    }
}

fn connect(window: &Umvc2Naomi) {
    let known = Rc::new(ink::Ink::default());
    let ink = window.global::<Ink>();
    let measured = |face| match face {
        Face::Poster => ink::Face::Poster,
        Face::Label => ink::Face::Label,
        Face::Body => ink::Face::Body,
        Face::Code => ink::Face::Code,
    };
    let by = known.clone();
    ink.on_width(move |text, face| by.of(&text, measured(face)).width);
    let by = known.clone();
    ink.on_left(move |text, face| by.of(&text, measured(face)).left);
    ink.on_wrap(move |text, width, size, taken| strings(&known.wrap(&text, width, size, taken)));

    let drop = window.global::<DropView>();
    drop.on_choose(choose_file);
    drop.on_ride(|| with_app(App::ride));
    drop.on_about(|| with_app(|app| app.about()));
    window.global::<RideView>().on_stop(|| with_app(App::stop));
    let page = window.global::<PageView>();
    page.on_main_key(|| with_app(App::main_key));
    page.on_back_key(|| with_app(|app| app.back()));
    page.on_booty(|| browse(BOOTY));
    page.on_get_newer(|| browse(&format!("{HOME}/releases/latest")));
    window.on_escape(|| with_app(|app| app.back()));

    let frame = window.global::<Frame>();
    frame.on_close(|| {
        let _ = slint::quit_event_loop();
    });
    let weak = window.as_weak();
    frame.on_resize(move |across, down| {
        if let Some(window) = weak.upgrade() {
            resize(&window, across, down);
        }
    });
    window.window().on_winit_window_event(|_, event| {
        match event {
            WindowEvent::HoveredFile(_) => with_app(|app| app.hover(true)),
            WindowEvent::HoveredFileCancelled => with_app(|app| app.hover(false)),
            WindowEvent::DroppedFile(file) => {
                let file = file.clone();
                with_app(move |app| app.drop_one(file));
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

/// The system's own window for picking a file.
fn choose_file(side: i32) {
    with_app(move |app| {
        let picked = rfd::AsyncFileDialog::new()
            .set_parent(&app.window.window().window_handle())
            .set_title(words::name(GAMES[side as usize]))
            .add_filter("NAOMI ROM", &["bin", "zip"])
            .add_filter("All files", &["*"])
            .pick_file();
        let _ = slint::spawn_local(async move {
            if let Some(file) = picked.await {
                let file = file.path().to_owned();
                with_app(move |app| app.take(vec![file], Some(side as usize)));
            }
        });
    });
}

/// Lets the desktop resize the window from an edge or a corner.
fn resize(window: &Umvc2Naomi, across: i32, down: i32) {
    let direction = match (across, down) {
        (-1, -1) => ResizeDirection::NorthWest,
        (0, -1) => ResizeDirection::North,
        (1, -1) => ResizeDirection::NorthEast,
        (-1, 0) => ResizeDirection::West,
        (1, 0) => ResizeDirection::East,
        (-1, 1) => ResizeDirection::SouthWest,
        (0, 1) => ResizeDirection::South,
        _ => ResizeDirection::SouthEast,
    };
    if let Some(Err(why)) = window.window().with_winit_window(|w| w.drag_resize_window(direction)) {
        log::warn!("the window cannot be resized: {why}");
    }
    // The desktop has the mouse now, and this press never ends here. Without an end, the edge would take the next one too.
    let window = window.as_weak();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(window) = window.upgrade() {
            window.window().dispatch_event(slint::platform::WindowEvent::PointerExited);
        }
    });
}

/// Opens a page in the browser.
fn browse(page: &str) {
    #[cfg(windows)]
    let open = Command::new("explorer").arg(page).spawn();
    #[cfg(target_os = "linux")]
    let open = Command::new("xdg-open").arg(page).spawn();
    #[cfg(target_os = "macos")]
    let open = Command::new("/usr/bin/open").arg(page).spawn();
    if let Err(why) = open {
        log::warn!("{page} does not open: {why}");
    }
}

/// Opens the folder of a file, with the file picked out where the system can do that.
fn show_file(file: &Path) {
    #[cfg(windows)]
    let shown = {
        use std::os::windows::process::CommandExt;
        Command::new("explorer").raw_arg(format!("/select,\"{}\"", file.display())).spawn().is_ok()
    };
    #[cfg(target_os = "macos")]
    let shown = Command::new("/usr/bin/open").arg("-R").arg(file).spawn().is_ok();
    #[cfg(target_os = "linux")]
    let shown = Command::new("dbus-send")
        .args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1"])
        .arg("org.freedesktop.FileManager1.ShowItems")
        .args([format!("array:string:{}", address(file)), "string:".to_owned()])
        .output()
        .is_ok_and(|said| said.status.success())
        || file.parent().is_some_and(|folder| Command::new("xdg-open").arg(folder).spawn().is_ok());
    if !shown {
        log::warn!("the folder of {} does not open", file.display());
    }
}

/// A file as an address. dbus-send takes a comma for the end of one.
#[cfg(target_os = "linux")]
fn address(file: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"/-_.~".contains(&b);
    let path = file.as_os_str().as_bytes().iter();
    path.fold("file://".to_owned(), |so_far, &b| {
        if plain(b) { so_far + &char::from(b).to_string() } else { format!("{so_far}%{b:02X}") }
    })
}

fn called(file: &Path) -> String {
    file.file_name().unwrap_or(file.as_os_str()).to_string_lossy().into_owned()
}

fn strings<T: AsRef<str>>(lines: &[T]) -> ModelRc<SharedString> {
    ModelRc::new(lines.iter().map(|line| line.as_ref().into()).collect::<VecModel<SharedString>>())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_an_address() {
        assert_eq!(address(Path::new("/home/a b/ü,1.bin")), "file:///home/a%20b/%C3%BC%2C1.bin");
    }
}
