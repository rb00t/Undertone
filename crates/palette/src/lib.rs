//! Turns wallpaper pixels into readable color palettes. Pure Rust, no macOS code.
mod accent;
mod color;
mod extract;
mod roles;

pub use accent::{nearest_accent, Accent};
pub use color::{contrast, Oklch, Rgb};
pub use extract::{analyze, Swatch, WallpaperColors};
pub use roles::{generate, Look, Palette, Style};
