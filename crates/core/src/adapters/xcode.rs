use super::{restart_note, Adapter, Choice, Target};
use crate::adapters::mac::components;
use crate::resource::{plist_text, Resource};
use crate::system::{Result, System};
use serde_json::Value;
use std::path::PathBuf;
use undertone_palette::{Palette, Rgb};

pub struct Xcode;

const BUNDLE: &str = "com.apple.dt.Xcode";
const BUILT_IN: &str =
    "Contents/SharedFrameworks/DVTUserInterfaceKit.framework/Versions/A/Resources/FontAndColorThemes";

fn folder(sys: &dyn System) -> PathBuf {
    sys.home().join("Library/Developer/Xcode/UserData/FontAndColorThemes")
}

fn syntax(p: &Palette, name: &str) -> Rgb {
    let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
    match name.trim_start_matches("xcode.syntax.") {
        "comment" | "comment.doc" | "markup.aside.kind" => p.muted,
        "comment.doc.keyword" | "mark" => p.muted.mix(p.text, 0.4),
        "keyword" => magenta,
        "string" => green,
        "character" | "number" => yellow,
        "url" | "attribute" => blue,
        "preprocessor" | "identifier.macro" | "identifier.macro.system" => red,
        "declaration.type" | "declaration.other" => p.accent,
        n if n.starts_with("identifier.type") || n.starts_with("identifier.class") => cyan,
        n if n.starts_with("identifier.function") => blue,
        n if n.starts_with("identifier.constant") || n.starts_with("identifier.variable") => {
            cyan.mix(p.text, 0.45)
        }
        _ => p.text,
    }
}

fn general(p: &Palette, name: &str) -> Option<Rgb> {
    Some(match name {
        "DVTSourceTextBackground" | "DVTConsoleTextBackgroundColor" => p.background,
        "DVTSourceTextCurrentLineHighlightColor" | "DVTMarkupTextBackgroundColor" => p.surface,
        "DVTSourceTextSelectionColor" | "DVTConsoleTextSelectionColor" => p.selection,
        "DVTSourceTextInsertionPointColor" | "DVTConsoleTextInsertionPointColor" => p.accent,
        "DVTSourceTextInvisiblesColor" | "DVTMarkupTextBorderColor" => p.border,
        "DVTMarkupTextLinkColor" | "DVTConsoleDebuggerPromptTextColor" => p.accent,
        "DVTDebuggerInstructionPointerColor" => p.selection,
        n if n.starts_with("DVTConsole") && n.ends_with("TextColor") => p.text,
        n if n.starts_with("DVTMarkupText") && n.ends_with("Color") => p.text,
        _ => return None,
    })
}

/// Recolors a copy of the theme in use, so fonts and spacing stay the same.
fn theme(sys: &dyn System, pref: &str, look: &str, p: &Palette) -> Result<String> {
    let current = sys.pref(BUNDLE, pref)?;
    let current = current.as_ref().and_then(|v| v.as_string()).unwrap_or_default().to_string();
    let app = sys.app(BUNDLE).ok_or("Xcode isn't installed")?;
    let built_in = app.path.join(BUILT_IN);
    let base = [
        folder(sys).join(&current),
        built_in.join(&current),
        built_in.join(format!("Default ({look}).xccolortheme")),
    ]
    .into_iter()
    .filter(|f| f.is_file())
    .find_map(|f| plist::Value::from_file(f).ok()?.into_dictionary())
    .ok_or("Xcode's own themes weren't found")?;
    let mut out = plist::Dictionary::new();
    for (key, value) in base {
        let value = if let Some(color) = general(p, &key) {
            format!("{} 1", components(color)).into()
        } else if key == "DVTSourceTextSyntaxColors" {
            let names = value.into_dictionary().unwrap_or_default();
            let colors: plist::Dictionary = names
                .into_iter()
                .map(|(name, _)| {
                    let color = format!("{} 1", components(syntax(p, &name)));
                    (name, plist::Value::from(color))
                })
                .collect();
            colors.into()
        } else {
            value
        };
        out.insert(key, value);
    }
    plist_text(&plist::Value::Dictionary(out))
}

impl Adapter for Xcode {
    fn id(&self) -> &'static str {
        "xcode"
    }
    fn name(&self) -> &'static str {
        "Xcode"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        let current = sys.pref(BUNDLE, "XCFontAndColorCurrentDarkTheme").ok()?;
        Some(Target::Ready(match current.as_ref().and_then(|v| v.as_string()) {
            Some(name) if name.starts_with("Scene") => "Takes over from Scene".into(),
            _ => "Light and dark editor themes".into(),
        }))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let mut out = Vec::new();
        for (pref, look, p) in [
            ("XCFontAndColorCurrentTheme", "Light", &choice.light),
            ("XCFontAndColorCurrentDarkTheme", "Dark", &choice.dark),
        ] {
            let file = format!("Undertone ({look}).xccolortheme");
            out.push((Resource::File { path: folder(sys).join(&file) }, theme(sys, pref, look, p)?.into()));
            let pref = Resource::Pref { domain: BUNDLE.into(), key: pref.into(), entry: None };
            out.push((pref, plist_text(&file.into())?.into()));
        }
        Ok(out)
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        restart_note(sys, BUNDLE, "Xcode")
    }
}
