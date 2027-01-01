use super::{first_time_note, json_without, Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::Value;
use std::path::{Path, PathBuf};
use undertone_palette::Palette;

pub struct Obsidian;

const BUNDLE: &str = "md.obsidian";

/// The settings folder of every vault Obsidian knows and that still exists.
fn vaults(sys: &dyn System) -> Vec<PathBuf> {
    let list = sys.home().join("Library/Application Support/obsidian/obsidian.json");
    let list = std::fs::read_to_string(list).unwrap_or_default();
    let list: Value = serde_json::from_str(&list).unwrap_or_default();
    let vaults = list["vaults"].as_object().into_iter().flat_map(|v| v.values());
    let mut found: Vec<PathBuf> = vaults
        .filter_map(|v| Some(PathBuf::from(v["path"].as_str()?).join(".obsidian")))
        .filter(|p| p.is_dir())
        .collect();
    found.sort();
    found.dedup();
    found
}

fn snippets(vault: &Path) -> Resource {
    Resource::Json { path: vault.join("appearance.json"), keys: vec!["enabledCssSnippets".into()] }
}

fn is_ours(snippet: &Value) -> bool {
    snippet == "undertone"
}

fn css(class: &str, p: &Palette) -> String {
    let hover = p.surface.mix(p.border, 0.5);
    let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
    let mut out = format!("body.{class} {{\n");
    for (name, c) in [
        ("background-primary", p.background),
        ("background-primary-alt", p.surface),
        ("background-secondary", p.surface),
        ("background-secondary-alt", p.surface),
        ("background-modifier-border", p.border),
        ("background-modifier-border-hover", p.muted),
        ("background-modifier-border-focus", p.accent),
        ("background-modifier-hover", hover),
        ("background-modifier-form-field", p.background),
        ("titlebar-background", p.surface),
        ("titlebar-background-focused", p.surface),
        ("tab-container-background", p.surface),
        ("text-normal", p.text),
        ("text-muted", p.muted),
        ("text-faint", p.muted),
        ("text-accent", p.accent),
        ("text-accent-hover", p.accent.mix(p.text, 0.25)),
        ("text-on-accent", p.on_accent),
        ("text-selection", p.selection),
        ("text-error", p.error),
        ("text-warning", p.warning),
        ("text-success", p.success),
        ("interactive-normal", hover),
        ("interactive-hover", p.border),
        ("interactive-accent", p.accent),
        ("interactive-accent-hover", p.accent.mix(p.text, 0.15)),
        ("color-accent", p.accent),
        ("color-accent-1", p.accent),
        ("color-accent-2", p.accent.mix(p.text, 0.15)),
        ("nav-item-color", p.text),
        ("graph-node", p.muted),
        ("graph-node-focused", p.accent),
        ("code-background", p.surface),
        ("code-normal", p.text),
        ("code-comment", p.muted),
        ("code-keyword", magenta),
        ("code-string", green),
        ("code-function", blue),
        ("code-value", yellow),
        ("code-property", cyan),
        ("code-tag", red),
        ("color-red", red),
        ("color-green", green),
        ("color-yellow", yellow),
        ("color-blue", blue),
        ("color-purple", magenta),
        ("color-cyan", cyan),
        ("color-orange", red.mix(yellow, 0.5)),
    ] {
        out += &format!("  --{name}: {c};\n");
    }
    out + "}\n"
}

impl Adapter for Obsidian {
    fn id(&self) -> &'static str {
        "obsidian"
    }
    fn name(&self) -> &'static str {
        "Obsidian"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(if vaults(sys).is_empty() {
            Target::Unavailable("Open a vault in Obsidian once first".into())
        } else {
            Target::Ready("Every vault, light and dark".into())
        })
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let mut out = Vec::new();
        let mut error = "open a vault in Obsidian once first".to_string();
        // Printing and exporting to PDF stay as they are.
        let text = format!(
            "/* Written by Undertone. Changes here are replaced. */\n@media screen {{\n{}{}}}\n",
            css("theme-light", &choice.light),
            css("theme-dark", &choice.dark)
        );
        for vault in vaults(sys) {
            let setting = snippets(&vault);
            let list = match setting.read(sys) {
                Ok(list) => list.and_then(|v| serde_json::from_str(v.as_str()?).ok()),
                // One vault that can't be used must not stop the others.
                Err(why) => {
                    error = why;
                    continue;
                }
            };
            let mut on: Vec<Value> = list.unwrap_or_default();
            if !on.iter().any(is_ours) {
                on.push("undertone".into());
            }
            let file = Resource::File { path: vault.join("snippets/undertone.css") };
            out.push((file, text.clone().into()));
            out.push((setting, Value::Array(on).to_string().into()));
        }
        if out.is_empty() {
            return Err(error);
        }
        Ok(out)
    }
    fn without_ours(&self, _: &Resource, value: &Value) -> Option<Value> {
        json_without(value, is_ours)
    }
    fn after(&self, sys: &dyn System, applied: bool) -> String {
        let vaults = vaults(sys);
        if applied && vaults.iter().any(|v| snippets(v).read(sys).is_err()) {
            return "Skipped a vault whose settings can't be read".into();
        }
        // It notices new colors by itself, but reads the list of snippets only when it opens.
        let notes = vaults.iter().map(|v| v.join("appearance.json"));
        let mut notes = notes.map(|file| first_time_note(sys, BUNDLE, "Obsidian", true, &file));
        notes.find(|n| !n.is_empty()).unwrap_or_default()
    }
}
