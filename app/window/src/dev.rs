//! For development only: an engine that is acted out, and a script that plays the person.
//!
//! `UMVC2_DEV` holds the script, one step after another with `;` between them: `drop FILE FILE`, `ride`, `rode` (waits for the result), `stop`, `about`,
//! `key`, `hover N`, `size W H`, `wait MS`, `shot FILE`, `quit`. With `UMVC2_DEV_PACE`, how many ms a hundredth of the work
//! takes, nothing is really made: a file is then what its name says (`mvc2`, `cvs2`, `zip`, `other`, `changed-mvc2` and so
//! on), `UMVC2_DEV_FAIL` is `full`, `locked` or `broken`, `UMVC2_DEV_NEWER` is how it goes with a newer UMVC2 (`works`, `unusable`,
//! `download` or `computer`), `UMVC2_DEV_APP` the version of a newer app, and the portraits are the PNG files in `UMVC2_DEV_PORTRAITS`.

use crate::{
    app::{App, Maker, with_app},
    screens::*,
};
use slint::ComponentHandle;
use std::{
    collections::VecDeque,
    env,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use umvc2_naomi_engine::{Failure, Game, Made, Newer, News, NotIt, NotUsed, Order, Part};

struct Pretend {
    pace: Duration,
}

pub fn maker() -> Option<Arc<dyn Maker>> {
    let pace = env::var("UMVC2_DEV_PACE").ok()?.parse().ok()?;
    Some(Arc::new(Pretend { pace: Duration::from_millis(pace) }))
}

fn game(name: &str) -> Game {
    if name.contains("cvs2") { Game::Cvs2 } else { Game::Mvc2 }
}

impl Maker for Pretend {
    fn glance(&self, file: &Path) -> Result<Game, NotIt> {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        match name.split(['-', '.']).next().unwrap_or_default() {
            "zip" => Err(NotIt::Compressed),
            "dreamcast" => Err(NotIt::Dreamcast),
            "disc" => Err(NotIt::Disc),
            "text" => Err(NotIt::NotNaomi),
            "ultimate" => Err(NotIt::Ultimate),
            "other" => Err(NotIt::Other("CRAZY TAXI".to_owned())),
            "size" => Err(NotIt::Size(game(&name))),
            "gone" => Err(NotIt::Unreadable),
            _ => Ok(game(&name)),
        }
    }

    fn identify(&self, file: &Path) -> Result<Game, NotIt> {
        let game = self.glance(file)?;
        std::thread::sleep(self.pace * 6);
        if file.to_string_lossy().contains("changed") { Err(NotIt::Changed(game)) } else { Ok(game) }
    }

    fn make(&self, _: &Order, tell: &(dyn Fn(News) + Sync), stop: &AtomicBool) -> Result<Made, Failure> {
        const NAMES: [&str; 4] = ["Kyosuke", "Yun", "Maki", "Vega"];
        const STAGES: [&str; 5] = ["Aomori", "Shanghai", "Nairobi", "London", "Osaka"];
        let failure = match env::var("UMVC2_DEV_FAIL").as_deref() {
            Ok("full") => Some(Failure::Full),
            Ok("locked") => Some(Failure::Locked),
            Ok("broken") => Some(Failure::Broken("stage 4: no such model".to_owned())),
            _ => None,
        };
        let update = env::var("UMVC2_DEV_NEWER").ok();
        let why = match update.as_deref() {
            Some("unusable") => Some(NotUsed::Unusable),
            Some("download") => Some(NotUsed::Download),
            Some("computer") => Some(NotUsed::Computer),
            _ => None,
        };
        if update.is_some() {
            for step in 0..50 {
                let (part, name) = match step {
                    0..3 => (Part::Asking, None),
                    3..15 => (Part::Getting, Some("0.3.4".to_owned())),
                    _ => (Part::Compiling, Some("0.3.4".to_owned())),
                };
                tell(News::Progress { part, name, share: step as f32 / 100.0 });
                std::thread::sleep(self.pace);
                if stop.load(Ordering::Relaxed) {
                    return Err(Failure::Stopped);
                }
            }
        }
        let share = |step: usize| if update.is_some() { 0.5 + step as f32 / 200.0 } else { step as f32 / 100.0 };
        for step in 0..=100_usize {
            let (part, name) = match step {
                0..4 => (Part::Reading, None),
                4..20 => (Part::Fighters, Some(NAMES[(step - 4) / 4])),
                20..80 => (Part::Stages, Some(STAGES[(step - 20) / 12])),
                80..88 => (Part::Sounds, None),
                _ => (Part::Writing, None),
            };
            tell(News::Progress { part, name: name.map(str::to_owned), share: share(step) });
            if part == Part::Fighters && step % 4 == 0 {
                let fighter = (step - 4) / 4;
                if let Some(picture) = portrait(NAMES[fighter]) {
                    let (width, height) = picture.dimensions();
                    tell(News::Portrait { fighter, width, height, rgba: picture.into_raw() });
                }
            }
            if step == 40
                && let Some(failure) = &failure
            {
                return Err(failure.clone());
            }
            std::thread::sleep(self.pace);
            if stop.load(Ordering::Relaxed) {
                return Err(Failure::Stopped);
            }
        }
        Ok(Made {
            umvc2: if update.is_some() && why.is_none() { "0.3.4" } else { "0.3.3" }.to_owned(),
            newer: why.map(|why| Newer { version: "0.3.4".to_owned(), why }),
        })
    }

    fn newer_app(&self) -> Option<String> {
        env::var("UMVC2_DEV_APP").ok()
    }
}

fn portrait(name: &str) -> Option<image::RgbaImage> {
    let folder = env::var_os("UMVC2_DEV_PORTRAITS")?;
    Some(image::open(Path::new(&folder).join(format!("{}.png", name.to_lowercase()))).ok()?.into_rgba8())
}

pub fn play() {
    if let Ok(script) = env::var("UMVC2_DEV") {
        next(script.split(';').map(|step| step.trim().to_owned()).collect());
    }
}

fn next(mut steps: VecDeque<String>) {
    let Some(step) = steps.pop_front() else { return };
    let mut words = step.split_whitespace();
    let what = words.next().unwrap_or_default().to_owned();
    let with: Vec<String> = words.map(str::to_owned).collect();
    let number = |n: usize| with.get(n).and_then(|w| w.parse::<i32>().ok()).unwrap_or_default();
    let mut wait = Duration::from_millis(1);
    match what.as_str() {
        "wait" => wait = Duration::from_millis(number(0) as u64),
        "drop" => with_app(move |app| app.take(with.iter().map(Into::into).collect(), None)),
        "ride" => with_app(App::ride),
        "stop" => with_app(App::stop),
        // Goes on when there is a result.
        "rode" => {
            with_app(move |app| {
                if app.window.get_now() == Screen::Ride {
                    steps.push_front("rode".to_owned());
                }
                let wait = Duration::from_millis(if steps.front().is_some_and(|step| step == "rode") { 4 } else { 0 });
                slint::Timer::single_shot(wait, move || next(steps));
            });
            return;
        }
        "about" => with_app(|app| app.about()),
        "key" => with_app(|app| app.window.global::<PageView>().invoke_main_key()),
        "hover" => {
            let over = number(0);
            with_app(move |app| app.window.global::<DropView>().set_over(over));
        }
        "size" => {
            let size = slint::PhysicalSize::new(number(0) as u32, number(1) as u32);
            with_app(move |app| app.window.window().set_size(size));
        }
        "shot" => with_app(move |app| {
            let picture = app.window.window().take_snapshot().expect("a picture of the window");
            image::save_buffer(
                &with[0],
                picture.as_bytes(),
                picture.width(),
                picture.height(),
                image::ColorType::Rgba8,
            )
            .expect("a place for the picture");
        }),
        "quit" => {
            let _ = slint::quit_event_loop();
        }
        other => panic!("no such step: {other}"),
    }
    slint::Timer::single_shot(wait, move || next(steps));
}
