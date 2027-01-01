use super::{first_time_note, Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::Value;
use std::path::PathBuf;
use undertone_palette::Palette;

pub struct WezTerm;

const BUNDLE: &str = "com.github.wez.wezterm";
const OWN: &str = "-- Written by Undertone.
local wezterm = require 'wezterm'
local config = wezterm.config_builder()
local file = wezterm.config_dir .. '/colors/undertone.toml'
wezterm.add_to_config_reload_watch_list(file)
config.color_scheme = 'Undertone'
local tabs = wezterm.color.load_scheme(file).tab_bar.inactive_tab
config.window_frame = { active_titlebar_bg = tabs.bg_color, inactive_titlebar_bg = tabs.bg_color }
return config
";

fn config(sys: &dyn System) -> PathBuf {
    let xdg = sys.home().join(".config/wezterm/wezterm.lua");
    let dot = sys.home().join(".wezterm.lua");
    if dot.is_file() {
        dot
    } else {
        xdg
    }
}

/// WezTerm's settings are a program, so Undertone writes that file only when there isn't one yet.
fn ours(sys: &dyn System) -> bool {
    std::fs::read_to_string(config(sys)).map_or(true, |text| text == OWN)
}

fn theme(p: &Palette) -> String {
    let list = |colors: &[undertone_palette::Rgb]| {
        colors.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")
    };
    let mut out = String::from(
        "# Written by Undertone. Changes here are replaced.\n[metadata]\nname = \"Undertone\"\n\n[colors]\n",
    );
    for (key, color) in [
        ("background", p.background),
        ("foreground", p.text),
        ("cursor_bg", p.accent),
        ("cursor_border", p.accent),
        ("cursor_fg", p.on_accent),
        ("selection_bg", p.selection),
        ("selection_fg", p.text),
        ("split", p.border),
    ] {
        out += &format!("{key} = \"{color}\"\n");
    }
    out += &format!("ansi = [{}]\nbrights = [{}]\n", list(&p.ansi[..8]), list(&p.ansi[8..]));
    for (tab, bg, fg) in [
        ("active_tab", p.background, p.text),
        ("inactive_tab", p.surface, p.muted),
        ("inactive_tab_hover", p.border, p.text),
        ("new_tab", p.surface, p.muted),
        ("new_tab_hover", p.border, p.text),
    ] {
        out += &format!("\n[colors.tab_bar.{tab}]\nbg_color = \"{bg}\"\nfg_color = \"{fg}\"\n");
    }
    out
}

impl Adapter for WezTerm {
    fn id(&self) -> &'static str {
        "wezterm"
    }
    fn name(&self) -> &'static str {
        "WezTerm"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        let text = std::fs::read_to_string(config(sys)).unwrap_or_default();
        Some(Target::Ready(if ours(sys) || text.contains("Undertone") {
            "Full palette".into()
        } else {
            "Set color_scheme to \"Undertone\" in its settings once".into()
        }))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let theme_file = sys.home().join(".config/wezterm/colors/undertone.toml");
        let mut out = vec![(Resource::File { path: theme_file }, theme(choice.palette()).into())];
        if ours(sys) {
            out.push((Resource::File { path: config(sys) }, OWN.into()));
        }
        Ok(out)
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        // WezTerm watches the settings file but not the colors. A new date makes it look again.
        if let Ok(file) = std::fs::File::options().append(true).open(config(sys)) {
            let _ = file.set_modified(std::time::SystemTime::now());
        }
        first_time_note(sys, BUNDLE, "WezTerm", ours(sys), &config(sys))
    }
}
