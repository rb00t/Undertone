use super::{Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::Value;
use std::path::PathBuf;
use undertone_palette::{Look, Palette};

pub struct Obs;

const BUNDLE: &str = "com.obsproject.obs-studio";
const ID: &str = "io.github.undertone";

fn folder(sys: &dyn System) -> PathBuf {
    sys.home().join("Library/Application Support/obs-studio")
}

/// A variant of OBS's own theme, so new versions of OBS keep working with it.
fn theme(p: &Palette) -> String {
    let (parent, dark) = match p.look {
        Look::Light => ("com.obsproject.Yami.Light", false),
        Look::Dark => ("com.obsproject.Yami", true),
    };
    let hover = p.surface.mix(p.border, 0.5);
    let mut out = format!(
        "/* Written by Undertone. Changes here are replaced. */\n@OBSThemeMeta {{\n    name: 'Undertone';\n    id: '{ID}';\n    extends: '{parent}';\n    author: 'Undertone';\n    dark: '{dark}';\n}}\n\n@OBSThemeVars {{\n"
    );
    for (name, color) in [
        ("grey1", p.muted),
        ("grey2", p.border),
        ("grey3", p.border),
        ("grey4", hover),
        ("grey5", hover),
        ("grey6", p.background),
        ("grey7", p.surface),
        ("grey8", p.background),
        ("bg_window", p.surface),
        ("bg_base", p.background),
        ("bg_preview", p.background),
        ("primary", p.selection),
        ("primary_light", p.selection.mix(p.accent, 0.3)),
        ("primary_lighter", p.accent),
        ("primary_dark", p.selection),
        ("primary_darker", p.selection),
        ("highlight_color", p.accent),
        ("text", p.text),
        ("text_light", p.text),
        ("text_muted", p.muted),
        ("text_disabled", p.muted),
        ("text_inactive", p.text),
        ("input_bg_hover", hover),
        ("input_bg_focus", hover),
        ("input_border_hover", p.muted),
        ("button_bg_disabled", p.surface),
        ("button_border_hover", p.muted),
        ("separator_hover", p.accent),
        ("scrollbar_handle", p.border),
        ("scrollbar_hover", p.muted),
        ("scrollbar_down", p.muted),
        ("scrollbar_border", p.surface),
    ] {
        out += &format!("    --{name}: {color};\n");
    }
    out + "}\n"
}

impl Adapter for Obs {
    fn id(&self) -> &'static str {
        "obs"
    }
    fn name(&self) -> &'static str {
        "OBS"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn needs_quit(&self) -> bool {
        true
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        let version = sys.app(BUNDLE)?.version;
        let mut parts = version.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        let version = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
        // Settings moved to user.ini in version 31.
        Some(if version < (31, 0) {
            Target::Unavailable("Needs OBS 31 or later".into())
        } else if folder(sys).join("user.ini").is_file() {
            Target::Ready("Window colors".into())
        } else {
            Target::Unavailable("Open OBS once first".into())
        })
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let folder = folder(sys);
        let setting = Resource::Ini {
            path: folder.join("user.ini"),
            section: "Appearance".into(),
            key: "Theme".into(),
        };
        Ok(vec![
            (Resource::File { path: folder.join("themes/Undertone.ovt") }, theme(choice.palette()).into()),
            (setting, ID.into()),
        ])
    }
}
