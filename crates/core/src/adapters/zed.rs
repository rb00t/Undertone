use super::{Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::{json, Map, Value};
use undertone_palette::{Look, Palette, Rgb};

pub struct Zed;

const BUNDLE: &str = "dev.zed.Zed";

fn style(p: &Palette) -> Value {
    let hover = p.surface.mix(p.border, 0.5);
    let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
    let mut out = Map::new();
    let groups: [(Rgb, &[&str]); 8] = [
        (
            p.background,
            &[
                "editor.background",
                "editor.gutter.background",
                "toolbar.background",
                "tab.active_background",
                "terminal.background",
            ],
        ),
        (
            p.surface,
            &[
                "background",
                "surface.background",
                "elevated_surface.background",
                "panel.background",
                "status_bar.background",
                "title_bar.background",
                "title_bar.inactive_background",
                "tab_bar.background",
                "tab.inactive_background",
                "editor.subheader.background",
                "editor.highlighted_line.background",
            ],
        ),
        (
            hover,
            &[
                "element.background",
                "element.hover",
                "element.disabled",
                "ghost_element.hover",
                "scrollbar.thumb.hover_background",
            ],
        ),
        (
            p.selection,
            &["element.active", "element.selected", "ghost_element.active", "ghost_element.selected"],
        ),
        (
            p.border,
            &["border", "border.variant", "border.disabled", "scrollbar.track.border", "editor.invisible"],
        ),
        (
            p.text,
            &[
                "text",
                "icon",
                "editor.foreground",
                "terminal.foreground",
                "terminal.bright_foreground",
                "editor.active_line_number",
                "editor.hover_line_number",
            ],
        ),
        (
            p.muted,
            &[
                "text.muted",
                "text.placeholder",
                "text.disabled",
                "icon.muted",
                "icon.disabled",
                "icon.placeholder",
                "editor.line_number",
                "terminal.dim_foreground",
                "hint",
                "hidden",
                "ignored",
                "predictive",
                "unreachable",
            ],
        ),
        (
            p.accent,
            &[
                "text.accent",
                "icon.accent",
                "border.focused",
                "border.selected",
                "link_text.hover",
                "panel.focused_border",
            ],
        ),
    ];
    for (color, names) in groups {
        for name in names {
            out.insert(name.to_string(), color.hex().into());
        }
    }
    for (color, names) in [
        (p.error, &["error", "deleted", "version_control.deleted"][..]),
        (p.warning, &["warning", "modified", "conflict", "version_control.modified"]),
        (p.success, &["success", "created", "version_control.added"]),
        (p.info, &["info", "renamed"]),
    ] {
        for name in names {
            out.insert(name.to_string(), color.hex().into());
            if !name.contains('.') {
                out.insert(format!("{name}.background"), p.background.mix(color, 0.12).hex().into());
                out.insert(format!("{name}.border"), p.background.mix(color, 0.35).hex().into());
            }
        }
    }
    for (name, color, alpha) in [
        ("editor.active_line.background", p.surface, "bf"),
        ("search.match_background", p.accent, "55"),
        ("drop_target.background", p.accent, "40"),
        ("editor.document_highlight.read_background", p.accent, "26"),
        ("editor.document_highlight.write_background", p.accent, "40"),
        ("scrollbar.thumb.background", p.muted, "4c"),
        ("ghost_element.background", p.background, "00"),
        ("scrollbar.track.background", p.background, "00"),
    ] {
        out.insert(name.into(), format!("{}{alpha}", color.hex()).into());
    }
    let names = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];
    for (i, name) in names.iter().enumerate() {
        out.insert(format!("terminal.ansi.{name}"), p.ansi[i].hex().into());
        out.insert(format!("terminal.ansi.bright_{name}"), p.ansi[i + 8].hex().into());
        out.insert(format!("terminal.ansi.dim_{name}"), p.ansi[i].mix(p.background, 0.35).hex().into());
    }
    let players: Vec<Value> = [p.accent, blue, magenta, green, yellow, cyan, red]
        .iter()
        .map(|c| json!({"cursor": c.hex(), "background": c.hex(), "selection": format!("{}40", c.hex())}))
        .collect();
    out.insert("players".into(), players.into());
    let mut syntax = Map::new();
    for (color, names) in [
        (p.muted, &["comment", "comment.doc", "hint", "predictive"][..]),
        (magenta, &["keyword", "preproc"]),
        (green, &["string", "text.literal", "diff.plus"]),
        (yellow, &["number", "boolean", "constant", "string.special", "string.special.symbol"]),
        (blue, &["function", "attribute", "property", "link_text"]),
        (cyan, &["type", "constructor", "enum", "variant", "namespace", "string.escape", "string.regex"]),
        (red, &["tag", "label", "variable.special", "selector", "selector.pseudo", "diff.minus"]),
        (p.accent, &["title", "link_uri", "emphasis", "emphasis.strong", "punctuation.list_marker"]),
        (
            p.text,
            &[
                "variable",
                "variable.parameter",
                "operator",
                "punctuation",
                "punctuation.bracket",
                "punctuation.delimiter",
                "punctuation.special",
                "primary",
                "embedded",
            ],
        ),
    ] {
        for name in names {
            syntax.insert(name.to_string(), json!({"color": color.hex()}));
        }
    }
    out.insert("syntax".into(), syntax.into());
    out.into()
}

impl Adapter for Zed {
    fn id(&self) -> &'static str {
        "zed"
    }
    fn name(&self) -> &'static str {
        "Zed"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(Target::Ready("Window and code colors".into()))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let folder = sys.home().join(".config/zed");
        let family = json!({
            "$schema": "https://zed.dev/schema/themes/v0.2.0.json",
            "name": "Undertone", "author": "Undertone",
            "themes": [
                {"name": "Undertone Light", "appearance": "light", "style": style(&choice.light)},
                {"name": "Undertone Dark", "appearance": "dark", "style": style(&choice.dark)},
            ],
        });
        let mode = match (choice.auto, choice.look) {
            (true, _) => "system",
            (_, Look::Light) => "light",
            (_, Look::Dark) => "dark",
        };
        let setting = json!({"mode": mode, "light": "Undertone Light", "dark": "Undertone Dark"});
        let text = serde_json::to_string_pretty(&family).map_err(|e| e.to_string())? + "\n";
        Ok(vec![
            (Resource::File { path: folder.join("themes/undertone.json") }, text.into()),
            (
                Resource::Json { path: folder.join("settings.json"), keys: vec!["theme".into()] },
                setting.to_string().into(),
            ),
        ])
    }
}
