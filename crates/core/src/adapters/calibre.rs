use super::{json_string, Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::{json, Value};
use undertone_palette::{Look, Palette};

pub struct Calibre;

const BUNDLE: &str = "net.kovidgoyal.calibre";

fn colors(p: &Palette) -> String {
    let faint = p.muted.mix(p.background, 0.35);
    json!({
        "WindowText": p.text.hex(), "Text": p.text.hex(), "ButtonText": p.text.hex(),
        "PlaceholderText": p.muted.hex(), "ToolTipText": p.text.hex(), "BrightText": p.error.hex(),
        "HighlightedText": p.on_accent.hex(), "Window": p.surface.hex(), "Base": p.background.hex(),
        "Button": p.surface.mix(p.border, 0.4).hex(), "AlternateBase": p.background.mix(p.surface, 0.6).hex(),
        "ToolTipBase": p.surface.hex(), "Highlight": p.accent.hex(), "Accent": p.accent.hex(),
        "Link": p.info.hex(), "LinkVisited": p.ansi[5].hex(),
        "WindowText-disabled": faint.hex(), "Text-disabled": faint.hex(), "ButtonText-disabled": faint.hex(),
    })
    .to_string()
}

impl Adapter for Calibre {
    fn id(&self) -> &'static str {
        "calibre"
    }
    fn name(&self) -> &'static str {
        "calibre"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn needs_quit(&self) -> bool {
        true
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(if sys.home().join("Library/Preferences/calibre/gui.json").is_file() {
            Target::Ready("Uses calibre's own interface style".into())
        } else {
            Target::Unavailable("Open calibre once first".into())
        })
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let path = sys.home().join("Library/Preferences/calibre/gui.json");
        let at = |keys: &[&str]| Resource::Json {
            path: path.clone(),
            keys: keys.iter().map(|k| k.to_string()).collect(),
        };
        let mode = match (choice.auto, choice.look) {
            (true, _) => "system",
            (_, Look::Light) => "light",
            (_, Look::Dark) => "dark",
        };
        let name = json_string("Undertone");
        Ok(vec![
            (at(&["light_palettes", "Undertone"]), colors(&choice.light).into()),
            (at(&["dark_palettes", "Undertone"]), colors(&choice.dark).into()),
            (at(&["light_palette_name"]), name.clone().into()),
            (at(&["dark_palette_name"]), name.into()),
            (at(&["color_palette"]), json_string(mode).into()),
            // calibre ignores palettes while it uses the macOS style.
            (at(&["ui_style"]), json_string("calibre").into()),
        ])
    }
}
