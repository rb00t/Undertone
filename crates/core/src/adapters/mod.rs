//! One small module per app. To support another app, add a module and list it in `all`.
mod alacritty;
mod bat;
mod btop;
mod calibre;
mod chromium;
mod firefox;
mod fzf;
mod ghostty;
mod iterm;
mod joplin;
mod kitty;
mod mac;
mod neovim;
mod obs;
mod obsidian;
mod opencode;
mod qbittorrent;
mod sublime;
mod terminal;
mod tmux;
mod typora;
mod vscode;
mod wezterm;
mod xcode;
mod zed;

use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::Value;
use std::path::{Path, PathBuf};
use undertone_palette::{Look, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Mac,
    Apps,
}

/// What the person picked.
#[derive(Clone, Debug)]
pub struct Choice {
    pub light: Palette,
    pub dark: Palette,
    /// The look to use where an app has only one.
    pub look: Look,
    /// Leave the Mac's light or dark setting alone.
    pub auto: bool,
}

impl Choice {
    pub fn palette(&self) -> &Palette {
        match self.look {
            Look::Light => &self.light,
            Look::Dark => &self.dark,
        }
    }

    pub(crate) fn label(&self) -> String {
        self.light.style.name().into()
    }
}

pub enum Target {
    /// Can be themed. The text says what to expect.
    Ready(String),
    /// Installed, but can't be themed. The text says why.
    Unavailable(String),
    /// macOS keeps other apps out of its settings until the person allows it.
    Locked,
}

pub trait Adapter: Send {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn group(&self) -> Group {
        Group::Apps
    }
    fn bundle(&self) -> Option<&'static str> {
        None
    }
    /// True for apps that overwrite their settings when they close.
    fn needs_quit(&self) -> bool {
        false
    }
    /// What to open the app with after Undertone closed it, so the person gets their work back.
    fn reopen_with(&self) -> &'static [&'static str] {
        &[]
    }
    /// `None` when the app isn't on this Mac.
    fn detect(&self, sys: &dyn System) -> Option<Target>;
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>>;
    /// For a setting that is a list the person also adds to: the list without Undertone's entries,
    /// or `None` if it has none.
    fn without_ours(&self, _resource: &Resource, _value: &Value) -> Option<Value> {
        None
    }
    /// True for apps that show an error when a color file goes before they've read their new settings.
    fn needs_a_moment(&self) -> bool {
        false
    }
    /// Runs after a change (`applied`) or after putting things back. Returns what the person should know.
    fn after(&self, _sys: &dyn System, _applied: bool) -> String {
        String::new()
    }
}

pub fn all() -> Vec<Box<dyn Adapter>> {
    vec![
        Box::new(mac::Appearance),
        Box::new(mac::Accent),
        Box::new(mac::Highlight),
        Box::new(mac::Folders),
        Box::new(chromium::CHROME),
        Box::new(chromium::BRAVE),
        Box::new(chromium::HELIUM),
        Box::new(chromium::VIVALDI),
        Box::new(firefox::FIREFOX),
        Box::new(firefox::ZEN),
        Box::new(ghostty::Ghostty),
        Box::new(terminal::Terminal),
        Box::new(iterm::ITerm),
        Box::new(kitty::Kitty),
        Box::new(wezterm::WezTerm),
        Box::new(alacritty::Alacritty),
        Box::new(tmux::Tmux),
        Box::new(neovim::Neovim),
        Box::new(fzf::Fzf),
        Box::new(bat::Bat),
        Box::new(btop::Btop),
        Box::new(xcode::Xcode),
        Box::new(vscode::VSCODE),
        Box::new(vscode::CURSOR),
        Box::new(vscode::VSCODIUM),
        Box::new(zed::Zed),
        Box::new(sublime::Sublime),
        Box::new(opencode::OpenCode),
        Box::new(obsidian::Obsidian),
        Box::new(typora::Typora),
        Box::new(obs::Obs),
        Box::new(calibre::Calibre),
        Box::new(qbittorrent::QBittorrent),
        Box::new(joplin::Joplin),
    ]
}

/// Undertone's own folder.
pub(crate) fn support(sys: &dyn System) -> PathBuf {
    sys.home().join("Library/Application Support/Undertone")
}

/// For apps that watch their settings file: one that didn't exist when they opened isn't watched.
fn first_time_note(sys: &dyn System, bundle: &str, name: &str, ours: bool, file: &Path) -> String {
    let created = std::fs::metadata(file).and_then(|m| m.created()).ok();
    let new = created.and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() < 5);
    if ours && new {
        restart_note(sys, bundle, name)
    } else {
        String::new()
    }
}

fn restart_note(sys: &dyn System, bundle: &str, name: &str) -> String {
    match sys.app(bundle) {
        Some(app) if app.running => format!("Restart {name} to see it"),
        _ => String::new(),
    }
}

/// Names another theme tool that already manages this file.
fn other_tool(path: &Path) -> Option<&'static str> {
    let text = std::fs::read_to_string(path).unwrap_or_default().to_lowercase();
    if text.contains(">>> undertone") {
        return None;
    }
    [("scene.conf", "Scene"), ("managed by scene", "Scene"), ("ricekit", "RiceKit")]
        .into_iter()
        .find(|(mark, _)| text.contains(mark))
        .map(|(_, name)| name)
}

fn ready(path: &Path, note: &str) -> Target {
    Target::Ready(match other_tool(path) {
        Some(tool) => format!("Takes over from {tool}"),
        None => note.into(),
    })
}

/// Takes out the entries that match, from a list written as JSON.
fn json_without(value: &Value, ours: impl Fn(&Value) -> bool) -> Option<Value> {
    let mut list: Vec<Value> = serde_json::from_str(value.as_str()?).ok()?;
    let len = list.len();
    list.retain(|entry| !ours(entry));
    (list.len() < len).then(|| Value::Array(list).to_string().into())
}

fn json_string(text: &str) -> String {
    Value::from(text).to_string()
}
