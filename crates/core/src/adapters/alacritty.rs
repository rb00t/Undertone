use super::{first_time_note, Adapter, Choice, Target};
use crate::resource::{read_text, Resource};
use crate::system::{Result, System};
use serde_json::Value;
use std::path::PathBuf;
use toml_edit::{Array, DocumentMut, Item};
use undertone_palette::Palette;

pub struct Alacritty;

const BUNDLE: &str = "org.alacritty";

/// The config Alacritty reads: the first of these that exists.
fn config(sys: &dyn System) -> PathBuf {
    let folder = sys.home().join(".config");
    let first = folder.join("alacritty/alacritty.toml");
    [first.clone(), folder.join("alacritty.toml"), sys.home().join(".alacritty.toml")]
        .into_iter()
        .find(|p| p.is_file())
        .unwrap_or(first)
}

fn read(sys: &dyn System) -> Result<DocumentMut> {
    let text = read_text(&config(sys))?.unwrap_or_default();
    text.parse().map_err(|_| "its settings file has a mistake in it".into())
}

fn theme(p: &Palette) -> String {
    let mut out = format!(
        "# Written by Undertone. Changes here are replaced.\n[colors.primary]\nbackground = \"{}\"\nforeground = \"{}\"\n\n\
         [colors.cursor]\ntext = \"{}\"\ncursor = \"{}\"\n\n[colors.selection]\ntext = \"{}\"\nbackground = \"{}\"\n",
        p.background, p.text, p.on_accent, p.accent, p.text, p.selection
    );
    let names = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];
    for (group, colors) in [("normal", &p.ansi[..8]), ("bright", &p.ansi[8..])] {
        out += &format!("\n[colors.{group}]\n");
        for (name, color) in names.iter().zip(colors) {
            out += &format!("{name} = \"{color}\"\n");
        }
    }
    out
}

impl Adapter for Alacritty {
    fn id(&self) -> &'static str {
        "alacritty"
    }
    fn name(&self) -> &'static str {
        "Alacritty"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(match read(sys) {
            // The file's own colors win over any it imports.
            Ok(doc) if doc.contains_key("colors") => {
                Target::Unavailable("Remove the colors from its settings file first".into())
            }
            Ok(_) => Target::Ready("Full palette".into()),
            Err(why) => Target::Unavailable(why),
        })
    }
    fn without_ours(&self, _: &Resource, value: &Value) -> Option<Value> {
        let mut list: toml_edit::Value = value.as_str()?.parse().ok()?;
        let entries = list.as_array_mut()?;
        let len = entries.len();
        entries.retain(|v| !v.as_str().is_some_and(|path| path.ends_with("/undertone.toml")));
        (entries.len() < len).then(|| list.to_string().into())
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let theme_file = config(sys).with_file_name("undertone.toml");
        let doc = read(sys)?;
        // Older versions keep the list outside any section.
        let keys: Vec<String> = if doc.contains_key("import") {
            vec!["import".into()]
        } else {
            vec!["general".into(), "import".into()]
        };
        let mut item: Option<&Item> = Some(doc.as_item());
        for key in &keys {
            item = item.and_then(|i| i.get(key));
        }
        let mut list = item.and_then(Item::as_array).cloned().unwrap_or_else(Array::new);
        let path = theme_file.to_string_lossy().into_owned();
        if !list.iter().any(|v| v.as_str() == Some(&path)) {
            list.push(path);
        }
        let list = toml_edit::Value::Array(list).decorated("", "").to_string();
        Ok(vec![
            (Resource::File { path: theme_file }, theme(choice.palette()).into()),
            (Resource::Toml { path: config(sys), keys }, list.into()),
        ])
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        let ours = read(sys).is_ok_and(|doc| doc.len() == 1 && doc.contains_key("general"));
        first_time_note(sys, BUNDLE, "Alacritty", ours, &config(sys))
    }
}
