//! Closing apps the way their Quit menu does, and opening them again.
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use undertone_core::OpenApp;

/// Long enough to answer a question the app may ask before it quits.
const PATIENCE: Duration = Duration::from_secs(45);

/// Process numbers of the copies that are really still running. macOS updates its own list
/// only while the main thread is idle, so ask the kernel too.
pub(crate) fn running(bundle: &str) -> Vec<i32> {
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle))
        .iter()
        .map(|a| a.processIdentifier())
        .filter(|pid| *pid > 0 && unsafe { libc::kill(*pid, 0) } == 0)
        .collect()
}

/// An app that quit, and where it was. A Mac can have two copies, and macOS may pick the other one.
pub struct Closed {
    app: OpenApp,
    path: Option<String>,
}

/// Asks the apps to quit, and returns the ones that did. An app may ask the person something
/// first, such as about a download, and stay open. It is never forced.
pub fn quit(apps: &[OpenApp]) -> Vec<Closed> {
    let mut waiting = Vec::new();
    for app in apps {
        let pids = running(app.bundle);
        if pids.is_empty() {
            continue;
        }
        let mut path = None;
        for one in
            NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(app.bundle))
        {
            path = path.or_else(|| one.bundleURL()?.path());
            one.terminate();
        }
        waiting.push((*app, pids, path.map(|p| p.to_string())));
    }
    let start = Instant::now();
    let mut closed = Vec::new();
    while !waiting.is_empty() && start.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(100));
        waiting.retain(|(app, pids, path)| {
            let open = pids.iter().any(|pid| unsafe { libc::kill(*pid, 0) } == 0);
            if !open {
                closed.push(Closed { app: *app, path: path.clone() });
            }
            open
        });
    }
    closed
}

/// Opens apps again behind the current window.
pub fn reopen(apps: &[Closed]) {
    for Closed { app, path } in apps {
        let mut open = Command::new("/usr/bin/open");
        match path {
            // An app can move itself while it quits, for example to update.
            Some(path) if std::path::Path::new(path).exists() => open.args(["-g", path]),
            _ => open.args(["-g", "-b", app.bundle]),
        };
        open.stdin(Stdio::null()).stderr(Stdio::null());
        if !app.reopen_with.is_empty() {
            open.arg("--args").args(app.reopen_with);
        }
        // If this fails the person can still open it themselves, and its settings are saved.
        let _ = open.status();
    }
}
