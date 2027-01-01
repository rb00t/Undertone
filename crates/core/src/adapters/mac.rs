use super::{Adapter, Choice, Group, Target};
use crate::resource::Resource;
use crate::system::{MacSetting, Result, System};
use serde_json::{json, Value};
use undertone_palette::{nearest_accent, Look, Oklch, Rgb};

pub struct Appearance;
pub struct Accent;
pub struct Highlight;
pub struct Folders;

fn available(sys: &dyn System, setting: MacSetting, note: &str) -> Option<Target> {
    Some(match sys.mac(setting) {
        Ok(_) => Target::Ready(note.into()),
        Err(_) => Target::Unavailable("Not available on this version of macOS".into()),
    })
}

fn one(setting: MacSetting, value: Value) -> Result<Vec<(Resource, Value)>> {
    Ok(vec![(Resource::Mac { setting }, value)])
}

pub(crate) fn components(c: Rgb) -> String {
    let [r, g, b] = c.unit();
    format!("{r:.6} {g:.6} {b:.6}")
}

impl Adapter for Appearance {
    fn id(&self) -> &'static str {
        "appearance"
    }
    fn name(&self) -> &'static str {
        "Light or dark"
    }
    fn group(&self) -> Group {
        Group::Mac
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        available(sys, MacSetting::Appearance, "Matches the look you pick")
    }
    fn edits(&self, _: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        if choice.auto {
            return Ok(Vec::new());
        }
        one(MacSetting::Appearance, json!({"dark": choice.look == Look::Dark, "auto": false}))
    }
}

impl Adapter for Accent {
    fn id(&self) -> &'static str {
        "accent"
    }
    fn name(&self) -> &'static str {
        "Accent color"
    }
    fn group(&self) -> Group {
        Group::Mac
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        available(sys, MacSetting::Accent, "Closest color macOS offers")
    }
    fn edits(&self, _: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        one(MacSetting::Accent, nearest_accent(choice.palette().accent).code().into())
    }
}

impl Adapter for Highlight {
    fn id(&self) -> &'static str {
        "highlight"
    }
    fn name(&self) -> &'static str {
        "Text highlight"
    }
    fn group(&self) -> Group {
        Group::Mac
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        available(sys, MacSetting::Highlight, "Matches the palette")
    }
    fn edits(&self, _: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        // macOS expects a light color here and darkens it itself in dark mode.
        let a = choice.palette().accent.oklch();
        let color = Oklch::new(0.86, a.c.min(0.10), a.h).rgb();
        one(MacSetting::Highlight, format!("{} Other", components(color)).into())
    }
}

impl Adapter for Folders {
    fn id(&self) -> &'static str {
        "folders"
    }
    fn name(&self) -> &'static str {
        "Folder color"
    }
    fn group(&self) -> Group {
        Group::Mac
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        available(sys, MacSetting::Folder, "Also colors tinted icons and widgets")
    }
    fn edits(&self, _: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let color = components(choice.palette().folder);
        one(MacSetting::Folder, json!({"tint": 10, "custom": format!("{color} 1.000000")}))
    }
}
