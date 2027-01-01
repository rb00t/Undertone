use super::{ready, Adapter, Choice, Target};
use crate::resource::{Comment, Resource};
use crate::system::{Result, System};
use serde_json::Value;
use std::fmt::Write;
use std::path::PathBuf;

pub struct Ghostty;

const BUNDLE: &str = "com.mitchellh.ghostty";
const SIGUSR2: i32 = 31;

/// The config Ghostty reads last, which has the final say.
fn config(sys: &dyn System) -> PathBuf {
    let app = sys.home().join("Library/Application Support/com.mitchellh.ghostty");
    let xdg = sys.home().join(".config/ghostty");
    [app.join("config.ghostty"), app.join("config"), xdg.join("config.ghostty"), xdg.join("config")]
        .into_iter()
        .find(|p| std::fs::metadata(p).is_ok_and(|m| m.len() > 0))
        .unwrap_or_else(|| xdg.join("config"))
}

/// Ghostty 1.2 and later reload on this signal; older versions would quit.
fn can_reload(version: &str) -> bool {
    let mut parts = version.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= (1, 2)
}

impl Adapter for Ghostty {
    fn id(&self) -> &'static str {
        "ghostty"
    }
    fn name(&self) -> &'static str {
        "Ghostty"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(ready(&config(sys), "Full palette"))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let p = choice.palette();
        let config = config(sys);
        let theme = config.with_file_name("undertone.conf");
        let mut text = String::from("# Written by Undertone. Changes here are replaced.\n");
        for (key, color) in [
            ("background", p.background),
            ("foreground", p.text),
            ("cursor-color", p.accent),
            ("cursor-text", p.on_accent),
            ("selection-background", p.selection),
            ("selection-foreground", p.text),
        ] {
            let _ = writeln!(text, "{key} = {color}");
        }
        for (i, color) in p.ansi.iter().enumerate() {
            let _ = writeln!(text, "palette = {i}={color}");
        }
        let include = format!("config-file = ?\"{}\"\n", theme.display());
        Ok(vec![
            (Resource::File { path: theme }, text.into()),
            (Resource::Block { path: config, comment: Comment::Hash }, include.into()),
        ])
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        match sys.app(BUNDLE) {
            Some(app) if app.running => {
                if can_reload(&app.version) && sys.signal(BUNDLE, SIGUSR2).is_ok() {
                    String::new()
                } else {
                    "Reload Ghostty's configuration to see it".into()
                }
            }
            _ => String::new(),
        }
    }
}

#[test]
fn only_reloads_versions_that_support_it() {
    for (version, yes) in [("1.1.3", false), ("1.2.0", true), ("1.4.0", true), ("2.0", true), ("", false)] {
        assert_eq!(can_reload(version), yes, "{version}");
    }
}
