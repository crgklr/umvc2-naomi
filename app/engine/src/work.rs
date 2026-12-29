//! How far the work is, and whether it is to stop.

use crate::{Failure, News, Part};
use std::sync::{
    Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, Ordering},
};

/// The smallest step of the progress that is told.
const STEP: f64 = 0.001;

pub struct Work<'a> {
    tell: &'a (dyn Fn(News) + Sync),
    stop: &'a AtomicBool,
    now: Mutex<Now>,
}

struct Now {
    /// What is being made. The last one that was begun is told.
    jobs: Vec<Job>,
    /// Of all the work, 0 to 1, and what of it has been told.
    share: f64,
    /// How much of all the work what is done now is.
    scale: f64,
    told: f64,
}

type Job = (Part, Option<String>);

/// Something is being made as long as this is there.
pub struct Running<'a, 'b> {
    work: &'a Work<'b>,
    job: Job,
}

impl<'a> Work<'a> {
    pub fn new(tell: &'a (dyn Fn(News) + Sync), stop: &'a AtomicBool) -> Self {
        Self { tell, stop, now: Mutex::new(Now { jobs: Vec::new(), share: 0.0, scale: 1.0, told: 0.0 }) }
    }

    /// Every loop that can take long asks this.
    pub fn check(&self) -> Result<(), Failure> {
        if self.stop.load(Ordering::Relaxed) { Err(Failure::Stopped) } else { Ok(()) }
    }

    #[must_use]
    pub fn begin(&self, part: Part, name: Option<String>) -> Running<'_, 'a> {
        let job = (part, name);
        let mut now = self.now();
        now.jobs.push(job.clone());
        self.tell(&mut now);
        Running { work: self, job }
    }

    /// What is done from here on is so much of what is left. Its own shares are again from 0 to 1.
    pub fn next(&self, share: f64) {
        let mut now = self.now();
        now.scale = share * (1.0 - now.share).max(0.0);
    }

    /// So much of the work has been done since the last time.
    pub fn advance(&self, share: f64) {
        let mut now = self.now();
        now.share += share * now.scale;
        if now.share >= now.told + STEP {
            self.tell(&mut now);
        }
    }

    pub fn portrait(&self, fighter: usize, ((width, height), rgba): ((u32, u32), Vec<u8>)) {
        (self.tell)(News::Portrait { fighter, width, height, rgba });
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// While it is locked, so that nothing older is told after something newer.
    fn tell(&self, now: &mut Now) {
        if let Some((part, name)) = now.jobs.last().cloned() {
            now.told = now.share;
            (self.tell)(News::Progress { part, name, share: now.share.min(1.0) as f32 });
        }
    }
}

impl Drop for Running<'_, '_> {
    fn drop(&mut self) {
        let mut now = self.work.now();
        let before = now.jobs.last().cloned();
        if let Some(at) = now.jobs.iter().rposition(|job| *job == self.job) {
            now.jobs.remove(at);
        }
        if now.jobs.last() != before.as_ref() {
            self.work.tell(&mut now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_still_runs_is_told_again() {
        let told = Mutex::new(Vec::new());
        let tell = |news| {
            if let News::Progress { name, share, .. } = news {
                told.lock().unwrap().push((name.unwrap(), share));
            }
        };
        let stop = AtomicBool::new(false);
        let work = Work::new(&tell, &stop);
        let long = work.begin(Part::Stages, Some("Osaka".into()));
        let short = work.begin(Part::Sounds, Some("Yun".into()));
        work.advance(0.5);
        work.advance(STEP / 4.0); // too little to tell
        drop(short);
        drop(long);
        assert_eq!(
            *told.lock().unwrap(),
            [("Osaka", 0.0), ("Yun", 0.0), ("Yun", 0.5), ("Osaka", 0.50025)]
                .map(|(name, share)| (name.to_owned(), share))
        );
        assert_eq!(work.check(), Ok(()));
        stop.store(true, Ordering::Relaxed);
        assert_eq!(work.check(), Err(Failure::Stopped));
    }
}
