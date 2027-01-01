//! Firefox and Zen. Colors the window through a style sheet in the profile, which the browser only
//! reads when a hidden setting is on. Websites stay as they are.
use super::{restart_note, Adapter, Choice, Target};
use crate::resource::{Comment, Resource};
use crate::system::{Result, System};
use serde_json::Value;
use std::io::ErrorKind;
use std::path::PathBuf;
use undertone_palette::{Palette, Rgb};

pub struct Firefox {
    id: &'static str,
    name: &'static str,
    bundle: &'static str,
    /// Inside `~/Library/Application Support`.
    folder: &'static str,
}

pub const FIREFOX: Firefox =
    Firefox { id: "firefox", name: "Firefox", bundle: "org.mozilla.firefox", folder: "Firefox" };
pub const ZEN: Firefox = Firefox { id: "zen", name: "Zen", bundle: "app.zen-browser.zen", folder: "zen" };

const SWITCH: &str = "user_pref(\"toolkit.legacyUserProfileCustomizations.stylesheets\", true);\n";

impl Firefox {
    fn profiles(&self, sys: &dyn System) -> std::io::Result<Vec<PathBuf>> {
        let root = sys.home().join("Library/Application Support").join(self.folder);
        let list = match std::fs::read_to_string(root.join("profiles.ini")) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            list => list?,
        };
        // `join` keeps an absolute path as it is, which is how profiles elsewhere are listed.
        let paths = list.lines().filter_map(|l| l.strip_prefix("Path=")).map(|p| root.join(p.trim()));
        let mut found: Vec<PathBuf> = paths.filter(|p| p.join("prefs.js").is_file()).collect();
        found.sort();
        found.dedup();
        Ok(found)
    }
}

fn css(light: &Palette, dark: &Palette) -> String {
    let hover = |p: &Palette| p.surface.mix(p.border, 0.5);
    let both = |f: &dyn Fn(&Palette) -> Rgb| format!("light-dark({}, {})", f(light), f(dark));
    let mut out = String::from(":root {\n");
    for (names, value) in [
        // Each color has its newer and its older name.
        (
            &[
                "--toolbox-background-color",
                "--toolbox-background-color-inactive",
                "--lwt-accent-color",
                "--lwt-accent-color-inactive",
                "--zen-main-browser-background",
                "--zen-main-browser-background-toolbar",
            ][..],
            both(&|p| p.surface),
        ),
        (
            &[
                "--toolbox-text-color",
                "--toolbox-text-color-inactive",
                "--lwt-text-color",
                "--toolbar-text-color",
                "--toolbar-color",
                "--toolbar-field-text-color",
                "--toolbar-field-color",
                "--toolbar-field-focus-color",
                "--toolbar-field-text-color-focus",
                "--panel-text-color",
                "--arrowpanel-color",
                "--tab-selected-textcolor",
                "--tab-selected-text-color",
                "--sidebar-text-color",
                "--toolbarbutton-icon-fill",
                "--urlbarView-highlight-color",
            ],
            both(&|p| p.text),
        ),
        (
            &[
                "--toolbar-background-color",
                "--toolbar-bgcolor",
                "--tab-selected-bgcolor",
                "--tab-selected-background-color",
                "--tabpanel-background-color",
                "--newtab-background-color",
                "--toolbar-field-focus-background-color",
                "--toolbar-field-background-color-focus",
                "--zen-colors-tertiary",
                "--zen-urlbar-background",
            ],
            both(&|p| p.background),
        ),
        (
            &[
                "--toolbar-field-background-color",
                "--panel-background-color",
                "--arrowpanel-background",
                "--sidebar-background-color",
                "--zen-colors-input-bg",
            ],
            both(&|p| p.surface),
        ),
        (
            &[
                "--panel-border-color",
                "--arrowpanel-border-color",
                "--chrome-content-separator-color",
                "--tabs-navbar-separator-color",
                "--sidebar-border-color",
                "--toolbar-field-border-color",
                "--zen-colors-border",
            ],
            both(&|p| p.border),
        ),
        (
            &[
                "--toolbarbutton-hover-background",
                "--toolbarbutton-background-color-hover",
                "--tab-hover-background-color",
                "--tab-background-color-hover",
                "--urlbarView-hover-background",
                "--zen-colors-hover-bg",
            ],
            both(&hover),
        ),
        (
            &[
                "--toolbarbutton-active-background",
                "--toolbarbutton-background-color-active",
                "--urlbarView-highlight-background",
                "--zen-colors-primary",
                "--zen-colors-secondary",
            ],
            both(&|p| p.selection),
        ),
        (
            &[
                "--color-accent-primary",
                "--focus-outline-color",
                "--link-color",
                "--tab-loading-fill",
                "--tab-line-color",
                "--toolbar-field-border-color-focus",
                "--toolbar-field-focus-border-color",
                "--zen-primary-color",
            ],
            both(&|p| p.accent),
        ),
    ] {
        for name in names {
            out += &format!("  {name}: {value} !important;\n");
        }
    }
    out += "}\n";
    let (surface, text, page) = (both(&|p| p.surface), both(&|p| p.text), both(&|p| p.background));
    out += &format!(
        "#navigator-toolbox, #sidebar-box, #sidebar-main {{ background-color: {surface} !important; color: {text} !important; }}\n\
         .urlbar-background {{ --zen-urlbar-background-base: {surface} !important; --zen-urlbar-background-transparent: {surface} !important; }}\n\
         .browserSidebarContainer {{ --zen-transparent-browser-background: {page} !important; }}\n\
         #zen-main-app-wrapper, #zen-browser-background {{ background: {surface} !important; }}\n"
    );
    out
}

/// The browser's own pages, such as settings and the new tab. The rule leaves out every website.
fn pages(light: &Palette, dark: &Palette) -> String {
    let both = |f: &dyn Fn(&Palette) -> Rgb| format!("light-dark({}, {})", f(light), f(dark));
    let mut out = String::from("@-moz-document url-prefix(\"about:\") {\n:root {\n");
    for (names, value) in [
        (
            &["--background-color-canvas", "--newtab-background-color", "--input-background-color"][..],
            both(&|p| p.background),
        ),
        (
            &[
                "--background-color-box",
                "--background-color-box-info",
                "--newtab-background-color-secondary",
                "--newtab-background-card",
            ],
            both(&|p| p.surface),
        ),
        (
            &[
                "--button-background-color",
                "--button-background-color-ghost-hover",
                "--background-color-list-item-hover",
                "--newtab-element-hover-color",
                "--newtab-button-background",
            ],
            both(&|p| p.surface.mix(p.border, 0.5)),
        ),
        (
            &[
                "--button-background-color-hover",
                "--button-background-color-active",
                "--border-color",
                "--border-color-deemphasized",
                "--newtab-element-active-color",
            ],
            both(&|p| p.border),
        ),
        (
            &[
                "--text-color",
                "--button-text-color",
                "--input-text-color",
                "--icon-color",
                "--newtab-text-primary-color",
                "--newtab-contextual-text-primary-color",
                "--newtab-button-text",
            ],
            both(&|p| p.text),
        ),
        (
            &[
                "--text-color-deemphasized",
                "--border-color-interactive",
                "--newtab-text-secondary-color",
                "--newtab-text-secondary-text",
                "--newtab-contextual-text-secondary-color",
            ],
            both(&|p| p.muted),
        ),
        (
            &[
                "--color-accent-primary",
                "--color-accent-primary-selected",
                "--link-color",
                "--focus-outline-color",
                "--button-background-color-primary",
                "--border-color-selected",
                "--newtab-primary-action-background",
            ],
            both(&|p| p.accent),
        ),
        (
            &[
                "--color-accent-primary-hover",
                "--color-accent-primary-active",
                "--link-color-hover",
                "--link-color-active",
                "--button-background-color-primary-hover",
                "--button-background-color-primary-active",
            ],
            both(&|p| p.accent.mix(p.text, 0.15)),
        ),
        (
            &[
                "--button-text-color-primary",
                "--text-color-accent-primary-selected",
                "--newtab-primary-element-text-color",
            ],
            both(&|p| p.on_accent),
        ),
    ] {
        for name in names {
            out += &format!("  {name}: {value} !important;\n");
        }
    }
    out + "}\n}\n"
}

impl Adapter for Firefox {
    fn id(&self) -> &'static str {
        self.id
    }
    fn name(&self) -> &'static str {
        self.name
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(self.bundle)
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(self.bundle)?;
        Some(match self.profiles(sys) {
            Err(e) if e.kind() == ErrorKind::PermissionDenied => Target::Locked,
            Err(e) => Target::Unavailable(format!("Its settings can't be read: {e}")),
            Ok(p) if p.is_empty() => Target::Unavailable(format!("Open {} once first", self.name)),
            Ok(_) => Target::Ready("Tabs, toolbar and menus".into()),
        })
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let css = css(&choice.light, &choice.dark);
        let mut out = Vec::new();
        for profile in self.profiles(sys).map_err(|e| format!("its settings can't be read: {e}"))? {
            let block = |name: &str| Resource::Block { path: profile.join(name), comment: Comment::Css };
            out.push((block("chrome/userChrome.css"), css.clone().into()));
            out.push((block("chrome/userContent.css"), pages(&choice.light, &choice.dark).into()));
            out.push((block("user.js"), SWITCH.into()));
        }
        Ok(out)
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        restart_note(sys, self.bundle, self.name)
    }
}
