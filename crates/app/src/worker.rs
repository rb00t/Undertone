//! Does slow work off the main thread and hands results back to the window.
use dispatch2::DispatchQueue;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use undertone_core::{Choice, Engine, Item, OpenApp, Report, Result};
use undertone_macos::apps;
use undertone_macos::wallpaper::{self, Display, Picture};
use undertone_palette::{analyze, WallpaperColors};

pub enum Job {
    Refresh,
    /// The last part of each names the apps to close first and open again.
    Apply(Box<Choice>, Vec<&'static str>, Vec<OpenApp>),
    Undo(Vec<OpenApp>),
    Restore(Vec<OpenApp>),
}

pub struct Status {
    pub items: Vec<Item>,
    pub undo: BTreeSet<String>,
    pub restore: BTreeSet<String>,
    pub can_undo: bool,
    pub can_restore: bool,
    /// False after a plain refresh.
    pub worked: bool,
    /// True after undo and restore.
    pub back: bool,
    /// Absent after a plain refresh.
    pub reports: Option<Result<Vec<Report>>>,
}

/// Closes the apps, does the work, and opens the ones that closed again, even if it failed.
pub fn with_closed<T>(open: &[OpenApp], work: impl FnOnce() -> T) -> T {
    let closed = apps::quit(open);
    let result = work();
    apps::reopen(&closed);
    result
}

fn on_main(f: impl FnOnce() + Send + 'static) {
    DispatchQueue::main().exec_async(f);
}

/// `done` runs on the main thread after every job.
pub fn start(done: fn(Result<Status>)) -> Sender<Job> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        let mut engine = match crate::mac().and_then(|m| Engine::open(Arc::new(m))) {
            Ok(engine) => engine,
            Err(why) => return on_main(move || done(Err(why))),
        };
        for job in receive {
            let back = matches!(job, Job::Undo(_) | Job::Restore(_));
            let worked = !matches!(job, Job::Refresh);
            let reports = match job {
                Job::Refresh => engine.refresh().err().map(Err),
                Job::Apply(choice, ids, open) => Some(with_closed(&open, || engine.apply(&choice, &ids))),
                Job::Undo(open) => Some(with_closed(&open, || engine.undo())),
                Job::Restore(open) => Some(with_closed(&open, || engine.restore())),
            };
            let status = Status {
                items: engine.items(),
                undo: engine.undo_ids(),
                restore: engine.restore_ids(),
                can_undo: engine.can_undo(),
                can_restore: engine.can_restore(),
                worked,
                back,
                reports,
            };
            on_main(move || done(Ok(status)));
        }
    });
    send
}

#[derive(Clone, PartialEq)]
pub enum Source {
    Display(Display),
    File(PathBuf),
}

/// A picture, and its colors unless it is empty.
pub struct Loaded {
    pub picture: Picture,
    pub colors: Option<WallpaperColors>,
}

/// `number` comes back with the picture, so an older, slower request can be ignored.
pub fn load(source: Source, number: u32, done: fn(u32, Result<Loaded>)) {
    std::thread::spawn(move || {
        let picture = match &source {
            Source::Display(display) => wallpaper::current(display, 1800, &crate::kept()),
            Source::File(path) => wallpaper::read(path, 1800),
        };
        let loaded = picture.map(|picture| Loaded { colors: analyze(&picture.pixels()), picture });
        on_main(move || done(number, loaded));
    });
}
