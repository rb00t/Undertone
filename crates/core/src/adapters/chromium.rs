//! Browsers built on Chromium. Colors the tabs, toolbar and menus, never the websites.
//!
//! The browser makes a light and a dark theme from one color, the same way its own
//! "Customize" panel does. These settings aren't among the ones Chromium protects.
use super::{Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::{json, Value};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use undertone_palette::{Look, Palette, Rgb};

pub struct Chromium {
    id: &'static str,
    name: &'static str,
    bundle: &'static str,
    /// Inside `~/Library/Application Support`.
    folder: &'static str,
}

pub const CHROME: Chromium =
    Chromium { id: "chrome", name: "Google Chrome", bundle: "com.google.Chrome", folder: "Google/Chrome" };
pub const BRAVE: Chromium = Chromium {
    id: "brave",
    name: "Brave",
    bundle: "com.brave.Browser",
    folder: "BraveSoftware/Brave-Browser",
};
pub const HELIUM: Chromium =
    Chromium { id: "helium", name: "Helium", bundle: "net.imput.helium", folder: "net.imput.helium" };

/// Has a theme system of its own, which takes a full palette.
pub const VIVALDI: Chromium =
    Chromium { id: "vivaldi", name: "Vivaldi", bundle: "com.vivaldi.Vivaldi", folder: "Vivaldi" };

const USER_COLOR: &str = "user_color_theme_id";

impl Chromium {
    fn root(&self, sys: &dyn System) -> PathBuf {
        sys.home().join("Library/Application Support").join(self.folder)
    }

    /// The settings file of every profile a person can open. macOS may refuse to show them,
    /// which must not look the same as a browser that was never opened.
    fn profiles(&self, sys: &dyn System) -> io::Result<Vec<PathBuf>> {
        let entries = match fs::read_dir(self.root(sys)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut found = Vec::new();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            if name != "Default" && !name.to_string_lossy().starts_with("Profile ") {
                continue;
            }
            let path = entry.path().join("Preferences");
            match fs::File::open(&path) {
                Ok(_) => found.push(path),
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        found.sort();
        Ok(found)
    }
}

/// An installed theme puts itself back whenever the browser starts, and only the browser can
/// turn it off: that switch is one Chromium protects.
fn has_installed_theme(preferences: &Path) -> bool {
    let id = fs::read_to_string(preferences)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v["extensions"]["theme"]["id"].as_str().map(String::from))
        .unwrap_or_default();
    // Extension ids are 32 letters. The built-in choices have other names, or none.
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_lowercase())
}

/// Colors are stored as signed 32-bit numbers with full opacity.
fn number(c: Rgb) -> i32 {
    i32::from_be_bytes([255, c.0, c.1, c.2])
}

/// How strongly the browser tints itself: 1 is its usual amount, 2 is close to gray.
fn variant(c: Rgb) -> i32 {
    if c.oklch().c < 0.03 {
        2
    } else {
        1
    }
}

const VIVALDI_THEMES: [&str; 2] = ["Undertone Light", "Undertone Dark"];

fn is_ours(theme: &Value) -> bool {
    theme["id"].as_str().is_some_and(|id| VIVALDI_THEMES.contains(&id))
}

fn vivaldi_theme(id: &str, p: &Palette) -> Value {
    json!({
        "engineVersion": 1, "id": id, "name": id, "version": 1, "url": "",
        "accentFromPage": false, "accentOnWindow": false, "accentSaturationLimit": 1,
        "alpha": 1, "blur": 0, "contrast": 0, "radius": 8, "preferSystemAccent": false,
        "backgroundImage": "", "backgroundPosition": "stretch", "backgroundSource": "",
        "colorPosition": "unified", "transparencyTabBar": false, "transparencyTabs": false,
        "colorBg": p.background.hex(), "colorFg": p.text.hex(), "colorHighlightBg": p.accent.hex(),
        "colorAccentBg": p.selection.hex(), "colorWindowBg": p.surface.hex(),
    })
}

/// Adds a light and a dark theme to the person's own, and picks them.
fn vivaldi(preferences: &Path, choice: &Choice) -> Vec<(Vec<&'static str>, String)> {
    let [light, dark] = VIVALDI_THEMES;
    let saved = fs::read_to_string(preferences).unwrap_or_default();
    let saved: Value = serde_json::from_str(&saved).unwrap_or_default();
    let mut themes = saved["vivaldi"]["themes"]["user"].as_array().cloned().unwrap_or_default();
    themes.retain(|t| !is_ours(t));
    themes.extend([vivaldi_theme(light, &choice.light), vivaldi_theme(dark, &choice.dark)]);
    let current = if choice.look == Look::Light { light } else { dark };
    // 1 follows the Mac's look, 0 keeps one theme.
    let follow = if choice.auto { "1" } else { "0" };
    vec![
        (vec!["vivaldi", "themes", "user"], Value::Array(themes).to_string()),
        (vec!["vivaldi", "themes", "current"], super::json_string(current)),
        (vec!["vivaldi", "theme", "schedule", "enabled"], follow.into()),
        (vec!["vivaldi", "theme", "schedule", "o_s"], json!({"light": light, "dark": dark}).to_string()),
    ]
}

impl Adapter for Chromium {
    fn id(&self) -> &'static str {
        self.id
    }
    fn name(&self) -> &'static str {
        self.name
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(self.bundle)
    }
    fn needs_quit(&self) -> bool {
        true
    }
    fn reopen_with(&self) -> &'static [&'static str] {
        &["--restore-last-session"]
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(self.bundle)?;
        let profiles = match self.profiles(sys) {
            Ok(profiles) => profiles,
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return Some(Target::Locked),
            Err(e) => return Some(Target::Unavailable(format!("Its settings can't be read: {e}"))),
        };
        let blocked = profiles.iter().filter(|p| has_installed_theme(p)).count();
        Some(if profiles.is_empty() {
            Target::Unavailable(format!("Open {} once first", self.name))
        } else if blocked == profiles.len() {
            Target::Unavailable("Reset its installed theme in its settings first".into())
        } else if blocked > 0 {
            Target::Ready("Skips profiles with an installed theme".into())
        } else {
            Target::Ready("Tabs, toolbar and menus".into())
        })
    }
    fn without_ours(&self, resource: &Resource, value: &Value) -> Option<Value> {
        match resource {
            Resource::Json { keys, .. } if keys.last()? == "user" => super::json_without(value, is_ours),
            _ => None,
        }
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let accent = choice.palette().accent;
        let scheme = match (choice.auto, choice.look) {
            (true, _) => 0,
            (_, Look::Light) => 1,
            (_, Look::Dark) => 2,
        };
        let values = vec![
            (vec!["browser", "theme", "user_color2"], number(accent).to_string()),
            (vec!["browser", "theme", "color_variant2"], variant(accent).to_string()),
            (vec!["browser", "theme", "color_scheme2"], scheme.to_string()),
            (vec!["browser", "theme", "is_grayscale2"], "false".into()),
            (vec!["extensions", "theme", "id"], super::json_string(USER_COLOR)),
            (vec!["extensions", "theme", "pack"], super::json_string("")),
        ];
        let mut edits = Vec::new();
        let profiles = self.profiles(sys).map_err(|e| format!("its settings can't be read: {e}"))?;
        for path in profiles.into_iter().filter(|p| !has_installed_theme(p)) {
            let values = if self.id == VIVALDI.id { vivaldi(&path, choice) } else { values.clone() };
            for (keys, value) in values {
                let keys = keys.iter().map(|k| k.to_string()).collect();
                edits.push((Resource::Json { path: path.clone(), keys }, value.into()));
            }
        }
        Ok(edits)
    }
}
