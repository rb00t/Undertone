use super::{Adapter, Choice, Target};
use crate::resource::{Comment, Resource};
use crate::system::{Result, System};
use serde_json::Value;

pub struct Fzf;

impl Adapter for Fzf {
    fn id(&self) -> &'static str {
        "fzf"
    }
    fn name(&self) -> &'static str {
        "fzf"
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.tool("fzf")?;
        Some(if sys.home().join(".zshrc").is_file() {
            Target::Ready("New terminal windows".into())
        } else {
            Target::Unavailable("Works only with a .zshrc file".into())
        })
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let p = choice.palette();
        let theme = sys.home().join(".config/fzf/undertone.sh");
        let colors: Vec<String> = [
            ("bg", p.background),
            ("fg", p.text),
            ("bg+", p.selection),
            ("fg+", p.text),
            ("hl", p.accent),
            ("hl+", p.accent),
            ("info", p.muted),
            ("prompt", p.accent),
            ("pointer", p.accent),
            ("marker", p.success),
            ("spinner", p.accent),
            ("header", p.muted),
            ("border", p.border),
            ("gutter", p.background),
        ]
        .iter()
        .map(|(name, color)| format!("{name}:{color}"))
        .collect();
        let text = format!(
            "# Written by Undertone. Changes here are replaced.\n# A shell inside a shell already has these, so take out the last ones first.\n: \"${{FZF_DEFAULT_OPTS:=}}\" \"${{UNDERTONE_FZF:=}}\"\nexport FZF_DEFAULT_OPTS=\"${{FZF_DEFAULT_OPTS/$UNDERTONE_FZF/}} --color={0}\"\nexport UNDERTONE_FZF=\" --color={0}\"\n",
            colors.join(",")
        );
        let include = "[ -r ~/.config/fzf/undertone.sh ] && . ~/.config/fzf/undertone.sh\n";
        Ok(vec![
            (Resource::File { path: theme }, text.into()),
            (Resource::Block { path: sys.home().join(".zshrc"), comment: Comment::Hash }, include.into()),
        ])
    }
}
