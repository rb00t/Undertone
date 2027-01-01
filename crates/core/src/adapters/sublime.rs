use super::{json_string, Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::{json, Value};
use undertone_palette::{Palette, Rgb};

pub struct Sublime;

const BUNDLE: &str = "com.sublimetext.4";

fn scheme(p: &Palette) -> Value {
    let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
    let rule = |scope: &str, c: Rgb| json!({"scope": scope, "foreground": c.hex()});
    json!({
        "name": "Undertone",
        "globals": {
            "background": p.background.hex(), "foreground": p.text.hex(), "caret": p.accent.hex(),
            "selection": p.selection.hex(), "selection_border": p.selection.hex(),
            "inactive_selection": p.surface.mix(p.border, 0.5).hex(), "line_highlight": p.surface.hex(),
            "gutter": p.background.hex(), "gutter_foreground": p.muted.hex(), "accent": p.accent.hex(),
            "guide": p.border.hex(), "active_guide": p.muted.hex(), "invisibles": p.border.hex(),
            "find_highlight": p.warning.hex(), "find_highlight_foreground": p.background.hex(),
            "misspelling": p.error.hex(), "line_diff_added": p.success.hex(),
            "line_diff_modified": p.warning.hex(), "line_diff_deleted": p.error.hex(),
        },
        "rules": [
            rule("comment, punctuation.definition.comment", p.muted),
            rule("string", green),
            rule("constant.numeric, constant.language, constant.character", yellow),
            rule("keyword, storage, storage.type, storage.modifier", magenta),
            rule("keyword.operator", p.text),
            rule("entity.name.function, support.function, variable.function", blue),
            rule("entity.name.class, entity.name.type, support.type, support.class, entity.name.namespace", cyan),
            rule("entity.name.tag, variable.language, constant.character.escape", red),
            rule("entity.other.attribute-name, meta.mapping.key string", blue),
            rule("markup.heading, entity.name.section", p.accent),
            rule("markup.inserted", p.success),
            rule("markup.deleted, invalid", p.error),
        ],
    })
}

impl Adapter for Sublime {
    fn id(&self) -> &'static str {
        "sublime"
    }
    fn name(&self) -> &'static str {
        "Sublime Text"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn needs_a_moment(&self) -> bool {
        true
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(Target::Ready("Window and code colors".into()))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let user = sys.home().join("Library/Application Support/Sublime Text/Packages/User");
        let mut out = Vec::new();
        for (name, p) in [("Undertone Light", &choice.light), ("Undertone Dark", &choice.dark)] {
            let text = serde_json::to_string_pretty(&scheme(p)).map_err(|e| e.to_string())? + "\n";
            let path = user.join(format!("{name}.sublime-color-scheme"));
            out.push((Resource::File { path }, text.into()));
        }
        for (key, value) in [
            ("color_scheme", "auto"),
            ("light_color_scheme", "Undertone Light.sublime-color-scheme"),
            ("dark_color_scheme", "Undertone Dark.sublime-color-scheme"),
            // Colors the sidebar and tabs to match the code.
            ("theme", "Adaptive.sublime-theme"),
        ] {
            let path = user.join("Preferences.sublime-settings");
            out.push((Resource::Json { path, keys: vec![key.into()] }, json_string(value).into()));
        }
        Ok(out)
    }
}
