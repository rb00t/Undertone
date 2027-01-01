use super::{Adapter, Choice, Target};
use crate::resource::{plist_text, Resource};
use crate::system::{Result, System};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use undertone_palette::{Palette, Rgb};

pub struct ITerm;

const BUNDLE: &str = "com.googlecode.iterm2";
const GUID: &str = "io.github.undertone.profile";
const DEFAULT: &str = "Default Bookmark Guid";

fn file(sys: &dyn System) -> PathBuf {
    sys.home().join("Library/Application Support/iTerm2/DynamicProfiles/undertone.json")
}

/// The profile the person used before. Undertone's one takes its font and everything else from it.
fn parent(sys: &dyn System) -> Option<String> {
    let current = sys.pref(BUNDLE, DEFAULT).ok()??.into_string()?;
    if current != GUID {
        return Some(current);
    }
    let saved = std::fs::read_to_string(file(sys)).unwrap_or_default();
    let saved: Value = serde_json::from_str(&saved).unwrap_or_default();
    let known = saved["Profiles"][0]["Dynamic Profile Parent GUID"].as_str().map(String::from);
    known.or_else(|| {
        // Someone deleted the file. Any of the person's own profiles is a better base than none.
        let own = sys.pref(BUNDLE, "New Bookmarks").ok()??;
        own.as_array()?.first()?.as_dictionary()?.get("Guid")?.as_string().map(String::from)
    })
}

fn colors(out: &mut Map<String, Value>, p: &Palette, suffix: &str) {
    let part = |v: u8| f64::from(v) / 255.0;
    let mut set = |name: &str, c: Rgb| {
        let value = json!({
            "Red Component": part(c.0), "Green Component": part(c.1), "Blue Component": part(c.2),
            "Alpha Component": 1.0, "Color Space": "sRGB",
        });
        out.insert(format!("{name}{suffix}"), value);
    };
    for (name, color) in [
        ("Background Color", p.background),
        ("Foreground Color", p.text),
        ("Bold Color", p.text),
        ("Link Color", p.accent),
        ("Cursor Color", p.accent),
        ("Cursor Text Color", p.on_accent),
        ("Selection Color", p.selection),
        ("Selected Text Color", p.text),
    ] {
        set(name, color);
    }
    for (i, color) in p.ansi.iter().enumerate() {
        set(&format!("Ansi {i} Color"), *color);
    }
}

impl Adapter for ITerm {
    fn id(&self) -> &'static str {
        "iterm"
    }
    fn name(&self) -> &'static str {
        "iTerm2"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(match parent(sys) {
            Some(_) => Target::Ready("New profile for new windows".into()),
            None => Target::Unavailable("Open iTerm2 once first".into()),
        })
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let mut profile = Map::new();
        profile.insert("Name".into(), "Undertone".into());
        profile.insert("Guid".into(), GUID.into());
        let parent = parent(sys).ok_or("open iTerm2 once first")?;
        profile.insert("Dynamic Profile Parent GUID".into(), parent.into());
        profile.insert("Use Separate Colors for Light and Dark Mode".into(), true.into());
        colors(&mut profile, choice.palette(), "");
        colors(&mut profile, &choice.light, " (Light)");
        colors(&mut profile, &choice.dark, " (Dark)");
        let text =
            serde_json::to_string_pretty(&json!({"Profiles": [profile]})).map_err(|e| e.to_string())?;
        let default = Resource::Pref { domain: BUNDLE.into(), key: DEFAULT.into(), entry: None };
        Ok(vec![
            (Resource::File { path: file(sys) }, (text + "\n").into()),
            (default, plist_text(&GUID.into())?.into()),
        ])
    }
}
