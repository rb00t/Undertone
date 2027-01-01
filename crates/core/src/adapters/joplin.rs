use super::{ready, restart_note, Adapter, Choice, Target};
use crate::resource::{Comment, Resource};
use crate::system::{Result, System};
use serde_json::Value;
use std::fmt::Write;

pub struct Joplin;

const BUNDLE: &str = "net.cozic.joplin-desktop";

impl Adapter for Joplin {
    fn id(&self) -> &'static str {
        "joplin"
    }
    fn name(&self) -> &'static str {
        "Joplin"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        let folder = sys.home().join(".config/joplin-desktop");
        Some(if folder.is_dir() {
            ready(&folder.join("userchrome.css"), "Window, editor and notes")
        } else {
            Target::Unavailable("Open Joplin once first".into())
        })
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let p = choice.palette();
        let hover = p.surface.mix(p.border, 0.5);
        let mut vars = String::from(":root, body {\n");
        for (name, color) in [
            ("background-color", p.background),
            ("background-color2", p.surface),
            ("background-color3", p.surface),
            ("background-color4", p.background),
            ("background-color5", p.accent),
            ("background-color-hover2", hover),
            ("background-color-hover3", hover),
            ("background-color-hover5", p.accent.mix(p.text, 0.2)),
            ("background-color-active3", p.selection),
            ("background-color-active5", p.accent.mix(p.text, 0.3)),
            ("color", p.text),
            ("color2", p.text),
            ("color3", p.text),
            ("color4", p.accent),
            ("color5", p.on_accent),
            ("color-faded", p.muted),
            ("color-faded2", p.muted),
            ("color-hover2", p.text),
            ("color-active2", p.text),
            ("color-warn", p.warning),
            ("color-warn3", p.warning),
            ("color-error", p.error),
            ("color-correct", p.success),
            ("destructive-color", p.error),
            ("divider-color", p.border),
            ("border-color4", p.border),
            ("selected-color", p.selection),
            ("selected-color2", p.selection),
            ("url-color", p.accent),
            ("focus-outline-color", p.accent),
            ("code-color", p.text),
            ("code-background-color", p.surface),
            ("code-border-color", p.border),
            ("search-marker-background-color", p.warning),
            ("search-marker-color", p.background),
            ("warning-background-color", p.selection),
            ("scrollbar-thumb-color", p.border),
            ("scrollbar-thumb-color2", p.border),
            ("scrollbar-thumb-color-hover", p.muted),
            ("scrollbar-thumb-color-hover2", p.muted),
        ] {
            let _ = writeln!(vars, "  --joplin-{name}: {color} !important;");
        }
        vars += "}\n";
        let (bg, text, accent, select) = (p.background, p.text, p.accent, p.selection);
        let chrome = format!(
            "{vars}.cm-editor, .cm-editor .cm-scroller, .cm-editor .cm-gutters {{ background-color: {bg} !important; color: {text} !important; }}\n\
             .cm-editor .cm-cursor {{ border-left-color: {accent} !important; }}\n\
             .cm-editor .cm-selectionBackground {{ background-color: {select} !important; }}\n"
        );
        let notes = format!(
            "{vars}html, body, #rendered-md {{ background-color: {bg} !important; color: {text} !important; }}\n\
             h1, h2, h3, h4, h5, h6 {{ color: {text} !important; }}\n\
             a {{ color: {accent} !important; }}\n\
             pre, code, .inline-code {{ background-color: {} !important; color: {text} !important; border-color: {} !important; }}\n\
             blockquote {{ border-left-color: {accent} !important; }}\n\
             th {{ background-color: {} !important; }}\n\
             td, th, hr {{ border-color: {} !important; }}\n",
            p.surface, p.border, p.surface, p.border
        );
        let block = |name: &str| Resource::Block {
            path: sys.home().join(".config/joplin-desktop").join(name),
            comment: Comment::Css,
        };
        Ok(vec![(block("userchrome.css"), chrome.into()), (block("userstyle.css"), notes.into())])
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        restart_note(sys, BUNDLE, "Joplin")
    }
}
