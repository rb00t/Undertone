use super::{restart_note, Adapter, Choice, Target};
use crate::resource::{Comment, Resource};
use crate::system::{Result, System};
use serde_json::Value;
use undertone_palette::Palette;

pub struct Typora;

const BUNDLE: &str = "abnerworks.Typora";

fn css(p: &Palette) -> String {
    let hover = p.surface.mix(p.border, 0.5);
    let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
    let mut out = String::from(":root {\n");
    for (name, c) in [
        ("bg-color", p.background),
        ("text-color", p.text),
        ("md-char-color", p.muted),
        ("meta-content-color", p.muted),
        ("primary-color", p.accent),
        ("primary-btn-border-color", p.accent),
        ("primary-btn-text-color", p.on_accent),
        ("window-border", p.border),
        ("side-bar-bg-color", p.surface),
        ("control-text-color", p.muted),
        ("control-text-hover-color", p.text),
        ("active-file-bg-color", p.selection),
        ("active-file-text-color", p.text),
        ("active-file-border-color", p.accent),
        ("item-hover-bg-color", hover),
        ("item-hover-text-color", p.text),
        ("select-text-bg-color", p.selection),
        ("select-text-font-color", p.text),
        ("search-select-bg-color", p.selection),
        ("rawblock-edit-panel-bd", p.surface),
    ] {
        out += &format!("  --{name}: {c} !important;\n");
    }
    let (bg, text, surface, border, accent, muted) =
        (p.background, p.text, p.surface, p.border, p.accent, p.muted);
    out += &format!(
        "}}\nhtml, body, content, #write {{ background-color: {bg} !important; color: {text} !important; }}\n\
         #typora-sidebar, .sidebar-content {{ background-color: {surface} !important; color: {text} !important; }}\n\
         #write h1, #write h2, #write h3, #write h4, #write h5, #write h6 {{ color: {text} !important; border-color: {border} !important; }}\n\
         #write a {{ color: {accent} !important; }}\n\
         #write blockquote {{ color: {muted} !important; border-left-color: {accent} !important; }}\n\
         #write code, #write tt, .md-fences, .CodeMirror {{ background-color: {surface} !important; color: {text} !important; border-color: {border} !important; }}\n\
         .code-tooltip, .code-tooltip-content {{ background: {surface} !important; color: {text} !important; }}\n\
         #write hr {{ background-color: {border} !important; }}\n\
         #write table th, #write table thead {{ background-color: {surface} !important; }}\n\
         #write table tr {{ background-color: {bg} !important; }}\n\
         #write table th, #write table td {{ border-color: {border} !important; }}\n\
         .cm-s-inner .cm-comment {{ color: {muted} !important; }}\n\
         .cm-s-inner .cm-keyword {{ color: {magenta} !important; }}\n\
         .cm-s-inner .cm-string {{ color: {green} !important; }}\n\
         .cm-s-inner .cm-number, .cm-s-inner .cm-atom {{ color: {yellow} !important; }}\n\
         .cm-s-inner .cm-def, .cm-s-inner .cm-property {{ color: {blue} !important; }}\n\
         .cm-s-inner .cm-variable, .cm-s-inner .cm-operator {{ color: {text} !important; }}\n\
         .cm-s-inner .cm-variable-2, .cm-s-inner .cm-variable-3, .cm-s-inner .cm-builtin {{ color: {cyan} !important; }}\n\
         .cm-s-inner .cm-tag {{ color: {red} !important; }}\n"
    );
    out
}

impl Adapter for Typora {
    fn id(&self) -> &'static str {
        "typora"
    }
    fn name(&self) -> &'static str {
        "Typora"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(Target::Ready("Window and writing".into()))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        // Typora adds this file to whichever theme is chosen, so the person's own theme stays.
        let path = sys.home().join("Library/Application Support/abnerworks.Typora/themes/base.user.css");
        // Only on screen, so printing and exporting to PDF stay as they are.
        let text = format!(
            "@media screen and (prefers-color-scheme: light) {{\n{}}}\n@media screen and (prefers-color-scheme: dark) {{\n{}}}\n",
            css(&choice.light),
            css(&choice.dark)
        );
        Ok(vec![(Resource::Block { path, comment: Comment::Css }, text.into())])
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        restart_note(sys, BUNDLE, "Typora")
    }
}
