use super::{ready, Adapter, Choice, Target};
use crate::resource::{Comment, Resource};
use crate::system::{Result, System};
use serde_json::Value;
use std::path::PathBuf;
use undertone_palette::Palette;

pub struct Kitty;

const BUNDLE: &str = "net.kovidgoyal.kitty";
const SIGUSR1: i32 = 30;

/// kitty uses the first folder that has settings. A new file in the first one would hide the second.
fn folder(sys: &dyn System) -> PathBuf {
    let usual = sys.home().join(".config/kitty");
    let mac = sys.home().join("Library/Preferences/kitty");
    if !usual.join("kitty.conf").exists() && mac.join("kitty.conf").exists() {
        mac
    } else {
        usual
    }
}

fn theme(p: &Palette) -> String {
    let mut text = String::from("# Written by Undertone. Changes here are replaced.\n");
    for (key, color) in [
        ("background", p.background),
        ("foreground", p.text),
        ("cursor", p.accent),
        ("cursor_text_color", p.on_accent),
        ("selection_background", p.selection),
        ("selection_foreground", p.text),
        ("url_color", p.accent),
        ("active_border_color", p.accent),
        ("inactive_border_color", p.border),
        ("active_tab_background", p.accent),
        ("active_tab_foreground", p.on_accent),
        ("inactive_tab_background", p.surface),
        ("inactive_tab_foreground", p.muted),
        ("tab_bar_background", p.surface),
    ] {
        text += &format!("{key} {color}\n");
    }
    for (i, color) in p.ansi.iter().enumerate() {
        text += &format!("color{i} {color}\n");
    }
    text
}

impl Adapter for Kitty {
    fn id(&self) -> &'static str {
        "kitty"
    }
    fn name(&self) -> &'static str {
        "kitty"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(ready(&folder(sys).join("kitty.conf"), "Full palette"))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let folder = folder(sys);
        let file =
            |name: &str, p: &Palette| (Resource::File { path: folder.join(name) }, Value::from(theme(p)));
        let config = Resource::Block { path: folder.join("kitty.conf"), comment: Comment::Hash };
        let mut out =
            vec![file("undertone.conf", choice.palette()), (config, "include undertone.conf\n".into())];
        // These win over everything else when the person has them.
        for (name, p) in [
            ("light-theme.auto.conf", &choice.light),
            ("no-preference-theme.auto.conf", &choice.light),
            ("dark-theme.auto.conf", &choice.dark),
        ] {
            if folder.join(name).exists() {
                out.push(file(name, p));
            }
        }
        Ok(out)
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        match sys.app(BUNDLE) {
            Some(app) if app.running && sys.signal(BUNDLE, SIGUSR1).is_err() => {
                "Reload kitty's configuration to see it".into()
            }
            _ => String::new(),
        }
    }
}
