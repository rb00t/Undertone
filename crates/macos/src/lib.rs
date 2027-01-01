//! The real Mac behind `undertone_core::System`, and reading the wallpaper.
pub mod apps;
mod mac;
pub mod prefs;
pub mod wallpaper;

pub use mac::Mac;
