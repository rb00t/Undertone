use super::{ready, Adapter, Choice, Target};
use crate::resource::{Comment, Resource};
use crate::system::{Result, System};
use serde_json::Value;
use std::fmt::Write;
use std::path::PathBuf;
use undertone_palette::Palette;

pub struct Tmux;

fn config(sys: &dyn System) -> PathBuf {
    let dot = sys.home().join(".tmux.conf");
    let xdg = sys.home().join(".config/tmux/tmux.conf");
    if xdg.exists() && !dot.exists() {
        xdg
    } else {
        dot
    }
}

fn options(p: &Palette) -> Vec<(&'static str, String)> {
    let on = |bg, fg| format!("bg={bg},fg={fg}");
    vec![
        ("status-style", on(p.surface, p.text)),
        ("window-status-style", on(p.surface, p.muted)),
        ("window-status-current-style", format!("{},bold", on(p.accent, p.on_accent))),
        ("window-status-activity-style", on(p.surface, p.warning)),
        ("window-status-bell-style", format!("{},bold", on(p.surface, p.error))),
        ("pane-border-style", format!("fg={}", p.border)),
        ("pane-active-border-style", format!("fg={}", p.accent)),
        ("message-style", on(p.surface, p.text)),
        ("message-command-style", on(p.surface, p.accent)),
        ("mode-style", on(p.selection, p.text)),
        // Older versions of tmux skip the options they don't know.
        ("copy-mode-match-style", on(p.selection, p.text)),
        ("copy-mode-current-match-style", on(p.accent, p.on_accent)),
        ("copy-mode-mark-style", on(p.selection, p.accent)),
        ("popup-style", on(p.background, p.text)),
        ("popup-border-style", format!("fg={}", p.accent)),
        ("menu-style", on(p.surface, p.text)),
        ("menu-selected-style", on(p.accent, p.on_accent)),
        ("menu-border-style", format!("fg={}", p.border)),
        ("clock-mode-colour", p.accent.hex()),
        ("display-panes-colour", p.muted.hex()),
        ("display-panes-active-colour", p.accent.hex()),
    ]
}

const NAMES: [&str; 21] = [
    "status-style",
    "window-status-style",
    "window-status-current-style",
    "window-status-activity-style",
    "window-status-bell-style",
    "pane-border-style",
    "pane-active-border-style",
    "message-style",
    "message-command-style",
    "mode-style",
    "copy-mode-match-style",
    "copy-mode-current-match-style",
    "copy-mode-mark-style",
    "popup-style",
    "popup-border-style",
    "menu-style",
    "menu-selected-style",
    "menu-border-style",
    "clock-mode-colour",
    "display-panes-colour",
    "display-panes-active-colour",
];

impl Adapter for Tmux {
    fn id(&self) -> &'static str {
        "tmux"
    }
    fn name(&self) -> &'static str {
        "tmux"
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.tool("tmux")?;
        Some(ready(&config(sys), "Status bar and pane borders"))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let theme = sys.home().join(".config/tmux/undertone.conf");
        let mut text = String::from("# Written by Undertone. Changes here are replaced.\n");
        for (name, value) in options(choice.palette()) {
            let _ = writeln!(text, "set -gq {name} \"{value}\"");
        }
        let include = format!("source-file -q \"{}\"\n", theme.display());
        Ok(vec![
            (Resource::File { path: theme }, text.into()),
            (Resource::Block { path: config(sys), comment: Comment::Hash }, include.into()),
        ])
    }
    fn after(&self, sys: &dyn System, applied: bool) -> String {
        let Some(tmux) = sys.tool("tmux") else { return String::new() };
        // These fail when no tmux session is running, which is fine.
        if !applied {
            for name in NAMES {
                if sys.run(&tmux, &["set", "-guq", name]).is_err() {
                    break;
                }
            }
        }
        let _ = sys.run(&tmux, &["source-file", "-q", &config(sys).to_string_lossy()]);
        String::new()
    }
}

#[test]
fn every_option_is_cleared_on_undo() {
    use undertone_palette::*;
    let w = analyze(&[Rgb(20, 90, 200)]).unwrap();
    let p = generate(&w, Style::Faithful, Look::Dark);
    assert_eq!(options(&p).iter().map(|o| o.0).collect::<Vec<_>>(), NAMES);
}
