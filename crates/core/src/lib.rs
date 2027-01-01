//! Applies a palette to macOS and apps, and puts everything back.
pub mod adapters;
mod engine;
mod jsonspan;
mod resource;
mod system;

pub use adapters::{Adapter, Choice, Group, Target};
pub use engine::{Engine, Item, OpenApp, Outcome, Report};
pub use resource::{Comment, Resource};
pub use system::{AppInfo, MacSetting, Result, System};
