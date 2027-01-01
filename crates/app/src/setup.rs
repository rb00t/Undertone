//! Being a well-behaved Mac app: living in Applications, opening at login, starting again.
use objc2::msg_send;
use objc2::rc::Retained;
use objc2_foundation::*;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use undertone_core::Result;

/// The `.app` this program runs from. `None` when it runs on its own, as during development.
pub fn bundle() -> Option<PathBuf> {
    let path = PathBuf::from(NSBundle::mainBundle().bundlePath().to_string());
    path.extension().is_some_and(|e| e == "app").then_some(path)
}

/// True for a copy opened from its disk image, or straight from the Downloads folder.
/// macOS runs a new download from a hidden read-only place, `AppTranslocation`.
pub fn misplaced(app: &Path) -> bool {
    app.starts_with("/Volumes")
        || app.components().any(|c| c.as_os_str() == "AppTranslocation" || c.as_os_str() == "Downloads")
}

/// Copies the app into `folder` and returns where it is now. An older copy goes to the Trash.
pub fn install(app: &Path, folder: &Path) -> Result<PathBuf> {
    let to = folder.join(app.file_name().ok_or("the app has no name")?);
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    // Copy next to the old one first, so a failure leaves that one alone.
    let fresh = folder.join(format!(".Undertone-{}.app", std::process::id()));
    let copied = Command::new("/usr/bin/ditto").arg(app).arg(&fresh).stderr(Stdio::null()).status();
    let moved = (|| {
        if !copied.is_ok_and(|s| s.success()) {
            return Err("copying didn't work".to_string());
        }
        if to.exists() {
            let old = NSURL::fileURLWithPath(&NSString::from_str(&to.to_string_lossy()));
            NSFileManager::defaultManager()
                .trashItemAtURL_resultingItemURL_error(&old, None)
                .map_err(|e| e.localizedDescription().to_string())?;
        }
        std::fs::rename(&fresh, &to).map_err(|e| e.to_string())
    })();
    if moved.is_err() {
        let _ = std::fs::remove_dir_all(&fresh);
    }
    moved.map(|()| to)
}

/// Puts the app where the person already keeps it, or in the shared Applications folder.
/// Someone without an administrator account can't write to that one and gets their own.
pub fn install_for_person(app: &Path) -> Result<PathBuf> {
    let own = std::env::home_dir().ok_or("no home folder")?.join("Applications");
    if app.file_name().is_some_and(|name| own.join(name).exists()) {
        return install(app, &own);
    }
    install(app, Path::new("/Applications")).or_else(|_| install(app, &own))
}

/// Opens the app once this copy has quit.
pub fn open_after_quit(app: &Path) -> bool {
    Command::new("/bin/sh")
        .args(["-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; exec /usr/bin/open \"$2\"", "sh"])
        .arg(std::process::id().to_string())
        .arg(app)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

pub fn opens_at_login() -> bool {
    bundle().is_some() && unsafe { SMAppService::mainAppService().status() } == SMAppServiceStatus::Enabled
}

pub fn open_at_login(on: bool) -> Result<()> {
    let service = unsafe { SMAppService::mainAppService() };
    let done = unsafe {
        if on {
            service.registerAndReturnError()
        } else {
            service.unregisterAndReturnError()
        }
    };
    done.map_err(|e| e.localizedDescription().to_string())
}

/// True when macOS opened the app because the person logged in, not because they asked for it.
/// Ask while the app finishes launching.
pub fn opened_by_login() -> bool {
    const PROPERTY: u32 = u32::from_be_bytes(*b"prdt");
    const LOGIN: u32 = u32::from_be_bytes(*b"lgit");
    let event = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent();
    let why: Option<Retained<NSAppleEventDescriptor>> =
        event.and_then(|e| unsafe { msg_send![&*e, paramDescriptorForKeyword: PROPERTY] });
    why.is_some_and(|w| w.enumCodeValue() == LOGIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_downloads_are_offered_a_move() {
        for (path, yes) in [
            ("/Volumes/Undertone/Undertone.app", true),
            ("/Users/x/Downloads/Undertone.app", true),
            ("/private/var/folders/a/T/AppTranslocation/B/d/Undertone.app", true),
            ("/Applications/Undertone.app", false),
            ("/Users/x/Applications/Undertone.app", false),
            ("/Users/x/code/dist/Undertone.app", false),
        ] {
            assert_eq!(misplaced(Path::new(path)), yes, "{path}");
        }
    }

    #[test]
    fn installing_copies_the_whole_app() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("from/Undertone.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(app.join("Contents/a"), "new").unwrap();
        let to = install(&app, &dir.path().join("to")).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("Contents/a")).unwrap(), "new");
        assert_eq!(std::fs::read_dir(dir.path().join("to")).unwrap().count(), 1);
        assert!(app.exists());
        assert!(install(&dir.path().join("none.app"), &dir.path().join("to")).is_err());
        assert_eq!(std::fs::read_dir(dir.path().join("to")).unwrap().count(), 1);
    }
}
