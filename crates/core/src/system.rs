//! What the core needs from the Mac. Tests use a fake one.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use undertone_palette::Rgb;

/// Errors are short sentences meant for the person using the app.
pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum MacSetting {
    /// `{"dark": bool, "auto": bool}`
    Appearance,
    /// The accent's number, see `Accent::code`. Absent means multicolor.
    Accent,
    /// `"r g b name"` with components from 0 to 1. Absent means it follows the accent.
    Highlight,
    /// `{"tint": number, "custom": "r g b a" or null}`
    Folder,
}

#[derive(Clone, Debug)]
pub struct AppInfo {
    pub path: PathBuf,
    pub version: String,
    pub running: bool,
}

pub trait System: Send + Sync {
    fn home(&self) -> &Path;
    fn pref(&self, domain: &str, key: &str) -> Result<Option<plist::Value>>;
    fn set_pref(&self, domain: &str, key: &str, value: Option<&plist::Value>) -> Result<()>;
    fn mac(&self, setting: MacSetting) -> Result<Option<Value>>;
    fn set_mac(&self, setting: MacSetting, value: Option<&Value>) -> Result<()>;
    /// An archived `NSColor`, the form Terminal stores.
    fn archive_color(&self, color: Rgb) -> Result<Vec<u8>>;
    fn app(&self, bundle_id: &str) -> Option<AppInfo>;
    /// Finds a command line tool in the usual places.
    fn tool(&self, name: &str) -> Option<PathBuf>;
    fn run(&self, program: &Path, args: &[&str]) -> Result<()>;
    fn signal(&self, bundle_id: &str, signal: i32) -> Result<()>;
}
