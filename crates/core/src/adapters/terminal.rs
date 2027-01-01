use super::{Adapter, Choice, Target};
use crate::resource::{plist_text, Resource};
use crate::system::{Result, System};
use serde_json::Value;

pub struct Terminal;

const DOMAIN: &str = "com.apple.Terminal";
const PROFILE: &str = "Undertone";
const ANSI: [&str; 8] = ["Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White"];

fn pref(key: &str, entry: Option<&str>) -> Resource {
    Resource::Pref { domain: DOMAIN.into(), key: key.into(), entry: entry.map(Into::into) }
}

impl Adapter for Terminal {
    fn id(&self) -> &'static str {
        "terminal"
    }
    fn name(&self) -> &'static str {
        "Terminal"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(DOMAIN)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(DOMAIN)?;
        let current = sys.pref(DOMAIN, "Default Window Settings").ok()?;
        Some(Target::Ready(match current.as_ref().and_then(|v| v.as_string()) {
            Some("Scene") => "Takes over from Scene".into(),
            _ => "New profile for new windows".into(),
        }))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let p = choice.palette();
        // Start from the profile in use, so fonts and window size stay the same.
        let current = sys.pref(DOMAIN, "Default Window Settings")?;
        let current = current.as_ref().and_then(|v| v.as_string()).unwrap_or("Basic");
        let mut profile = sys
            .pref(DOMAIN, "Window Settings")?
            .and_then(|v| v.into_dictionary())
            .and_then(|mut d| d.remove(current))
            .and_then(|v| v.into_dictionary())
            .unwrap_or_default();
        profile.insert("name".into(), PROFILE.into());
        profile.insert("type".into(), "Window Settings".into());
        if !profile.contains_key("ProfileCurrentVersion") {
            profile.insert("ProfileCurrentVersion".into(), plist::Value::Real(2.07));
        }
        let mut colors = vec![
            ("BackgroundColor".to_string(), p.background),
            ("TextColor".into(), p.text),
            ("TextBoldColor".into(), p.text),
            ("CursorColor".into(), p.accent),
            ("SelectionColor".into(), p.selection),
        ];
        for (i, name) in ANSI.iter().enumerate() {
            colors.push((format!("ANSI{name}Color"), p.ansi[i]));
            colors.push((format!("ANSIBright{name}Color"), p.ansi[i + 8]));
        }
        for (key, color) in colors {
            profile.insert(key, plist::Value::Data(sys.archive_color(color)?));
        }
        let profile = plist_text(&plist::Value::Dictionary(profile))?;
        let name = plist_text(&PROFILE.into())?;
        Ok(vec![
            (pref("Window Settings", Some(PROFILE)), profile.into()),
            (pref("Default Window Settings", None), name.clone().into()),
            (pref("Startup Window Settings", None), name.into()),
        ])
    }
    fn after(&self, sys: &dyn System, applied: bool) -> String {
        match sys.app(DOMAIN) {
            Some(app) if app.running && applied => "Open a new window to see it".into(),
            _ => String::new(),
        }
    }
}
