//! VS Code and the editors made from it. Colors its built-in "Modern" themes, so nothing is
//! installed, and light and dark both work when it follows the Mac.
use super::{Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use undertone_palette::{Look, Palette, Rgb};

pub struct Code {
    id: &'static str,
    name: &'static str,
    bundle: &'static str,
    /// Inside `~/Library/Application Support`.
    folder: &'static str,
}

pub const VSCODE: Code =
    Code { id: "vscode", name: "VS Code", bundle: "com.microsoft.VSCode", folder: "Code" };
pub const CURSOR: Code = Code {
    id: "cursor",
    name: "Cursor (Grok Build)",
    bundle: "com.todesktop.230313mzl4w4u92",
    folder: "Cursor",
};
pub const VSCODIUM: Code =
    Code { id: "vscodium", name: "VSCodium", bundle: "com.vscodium", folder: "VSCodium" };

fn window(p: &Palette) -> Value {
    let hover = p.surface.mix(p.border, 0.5);
    let [black, red, green, yellow, blue, magenta, cyan, white, rest @ ..] = p.ansi;
    let groups: [(Rgb, &[&str]); 14] = [
        (
            p.background,
            &[
                "editor.background",
                "editorGutter.background",
                "tab.activeBackground",
                "terminal.background",
                "panel.background",
                "breadcrumb.background",
                "peekViewEditor.background",
                "editorGroupHeader.noTabsBackground",
                "input.background",
                "checkbox.background",
                "dropdown.background",
                "notebook.editorBackground",
                "tab.unfocusedHoverBackground",
                "tab.selectedBackground",
                "settings.dropdownBackground",
                "tab.activeBorder",
                "tab.unfocusedActiveBorder",
            ],
        ),
        (
            p.surface,
            &[
                "activityBar.background",
                "sideBar.background",
                "sideBarSectionHeader.background",
                "titleBar.activeBackground",
                "titleBar.inactiveBackground",
                "statusBar.background",
                "statusBar.noFolderBackground",
                "statusBar.debuggingBackground",
                "statusBarItem.remoteBackground",
                "editorGroupHeader.tabsBackground",
                "tab.inactiveBackground",
                "tab.unfocusedInactiveBackground",
                "editorWidget.background",
                "editorHoverWidget.background",
                "editorSuggestWidget.background",
                "quickInput.background",
                "menu.background",
                "notifications.background",
                "notificationCenterHeader.background",
                "dropdown.listBackground",
                "peekViewResult.background",
                "peekViewTitle.background",
                "textCodeBlock.background",
                "textBlockQuote.background",
                "welcomePage.tileBackground",
                "debugToolBar.background",
                "commandCenter.background",
                "editorStickyScroll.background",
                "sideBarTitle.background",
                "keybindingLabel.background",
                "statusBar.inactiveBackground",
                "editorGroupHeader.connectedTabsBackground",
                "diffEditor.unchangedRegionBackground",
            ],
        ),
        (
            hover,
            &[
                "list.hoverBackground",
                "list.inactiveSelectionBackground",
                "tab.hoverBackground",
                "statusBarItem.hoverBackground",
                "toolbar.hoverBackground",
                "button.secondaryBackground",
                "editorStickyScrollHover.background",
                "commandCenter.activeBackground",
                "welcomePage.tileHoverBackground",
                "modernActivityBarItem.activeBackground",
                "modernActivityBarItem.hoverBackground",
                "editor.inactiveSelectionBackground",
                "terminal.inactiveSelectionBackground",
                "statusBarItem.compactHoverBackground",
                "list.dropBackground",
                "textPreformat.background",
            ],
        ),
        (
            p.border,
            &[
                "activityBar.border",
                "sideBar.border",
                "sideBarSectionHeader.border",
                "titleBar.border",
                "statusBar.border",
                "panel.border",
                "tab.border",
                "editorGroup.border",
                "editorGroupHeader.tabsBorder",
                "input.border",
                "dropdown.border",
                "checkbox.border",
                "widget.border",
                "menu.border",
                "menu.separatorBackground",
                "notifications.border",
                "editorWidget.border",
                "editorHoverWidget.border",
                "editorSuggestWidget.border",
                "pickerGroup.border",
                "commandCenter.border",
                "editorIndentGuide.background1",
                "editorWhitespace.foreground",
                "textBlockQuote.border",
                "keybindingLabel.border",
                "modernActivityBar.border",
                "surface.border",
                "agentsPanel.border",
                "agentsChatInput.border",
                "agentsNewSessionButton.border",
                "settings.dropdownBorder",
                "settings.numberInputBorder",
                "settings.textInputBorder",
                "searchEditor.textInputBorder",
                "panelInput.border",
                "notebook.cellBorderColor",
                "textSeparator.foreground",
                "editorOverviewRuler.border",
                "tab.lastPinnedBorder",
                "tab.unfocusedActiveBorderTop",
                "button.secondaryHoverBackground",
            ],
        ),
        (
            p.text,
            &[
                "foreground",
                "editor.foreground",
                "sideBar.foreground",
                "sideBarTitle.foreground",
                "sideBarSectionHeader.foreground",
                "activityBar.foreground",
                "titleBar.activeForeground",
                "statusBar.foreground",
                "statusBar.noFolderForeground",
                "statusBar.debuggingForeground",
                "statusBarItem.remoteForeground",
                "statusBarItem.hoverForeground",
                "tab.activeForeground",
                "input.foreground",
                "dropdown.foreground",
                "menu.foreground",
                "quickInput.foreground",
                "notifications.foreground",
                "terminal.foreground",
                "editorWidget.foreground",
                "editorHoverWidget.foreground",
                "editorSuggestWidget.foreground",
                "list.hoverForeground",
                "list.activeSelectionForeground",
                "list.inactiveSelectionForeground",
                "list.focusForeground",
                "quickInputList.focusForeground",
                "menu.selectionForeground",
                "editorSuggestWidget.selectedForeground",
                "button.secondaryForeground",
                "editorLineNumber.activeForeground",
                "panelTitle.activeForeground",
                "commandCenter.foreground",
                "keybindingLabel.foreground",
                "breadcrumb.focusForeground",
                "textPreformat.foreground",
                "settings.headerForeground",
                "notificationCenterHeader.foreground",
                "inputOption.activeForeground",
                "list.activeSelectionIconForeground",
                "quickInputList.focusIconForeground",
                "modernActivityBarItem.activeForeground",
                "modernActivityBarItem.hoverForeground",
                "tab.selectedForeground",
            ],
        ),
        (
            p.muted,
            &[
                "descriptionForeground",
                "activityBar.inactiveForeground",
                "tab.inactiveForeground",
                "tab.unfocusedActiveForeground",
                "titleBar.inactiveForeground",
                "input.placeholderForeground",
                "editorLineNumber.foreground",
                "panelTitle.inactiveForeground",
                "breadcrumb.foreground",
                "icon.foreground",
                "editorCodeLens.foreground",
                "gitDecoration.ignoredResourceForeground",
                "editorIndentGuide.activeBackground1",
            ],
        ),
        (
            p.accent,
            &[
                "focusBorder",
                "button.background",
                "badge.background",
                "activityBarBadge.background",
                "activityBar.activeBorder",
                "tab.activeBorderTop",
                "panelTitle.activeBorder",
                "progressBar.background",
                "textLink.foreground",
                "textLink.activeForeground",
                "editorCursor.foreground",
                "terminalCursor.foreground",
                "list.highlightForeground",
                "inputOption.activeBorder",
                "pickerGroup.foreground",
                "notificationLink.foreground",
                "editorLink.activeForeground",
                "statusBarItem.prominentBackground",
                "sash.hoverBorder",
                "tab.selectedBorderTop",
                "terminal.tab.activeBorder",
                "statusBar.focusBorder",
                "statusBarItem.focusBorder",
                "agentsChatInput.focusBorder",
                "quickInputList.focusHighlightForeground",
                "list.focusAndSelectionOutline",
                "welcomePage.progress.foreground",
                "settings.modifiedItemIndicator",
            ],
        ),
        (
            p.on_accent,
            &[
                "button.foreground",
                "badge.foreground",
                "activityBarBadge.foreground",
                "statusBarItem.prominentForeground",
            ],
        ),
        (
            p.selection,
            &[
                "editor.selectionBackground",
                "terminal.selectionBackground",
                "list.activeSelectionBackground",
                "list.focusBackground",
                "quickInputList.focusBackground",
                "menu.selectionBackground",
                "editorSuggestWidget.selectedBackground",
                "inputOption.activeBackground",
                "actionBar.toggledBackground",
                "notebook.selectedCellBackground",
                "selection.background",
            ],
        ),
        (p.accent.mix(p.text, 0.15), &["button.hoverBackground"]),
        (
            p.error,
            &[
                "statusBarItem.errorBackground",
                "errorForeground",
                "editorError.foreground",
                "editorGutter.deletedBackground",
                "gitDecoration.deletedResourceForeground",
                "list.errorForeground",
            ],
        ),
        (
            p.warning,
            &[
                "editorWarning.foreground",
                "editorGutter.modifiedBackground",
                "gitDecoration.modifiedResourceForeground",
                "list.warningForeground",
            ],
        ),
        (
            p.success,
            &[
                "editorGutter.addedBackground",
                "gitDecoration.addedResourceForeground",
                "gitDecoration.untrackedResourceForeground",
            ],
        ),
        (p.info, &["editorInfo.foreground"]),
    ];
    let mut out = Map::new();
    for (color, names) in groups {
        for name in names {
            out.insert(name.to_string(), color.hex().into());
        }
    }
    let normal = [black, red, green, yellow, blue, magenta, cyan, white];
    let names = ["Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White"];
    for (i, name) in names.iter().enumerate() {
        out.insert(format!("terminal.ansi{name}"), normal[i].hex().into());
        out.insert(format!("terminal.ansiBright{name}"), rest[i].hex().into());
    }
    // These lie on top of text, so they need to be see-through.
    out.insert("editor.lineHighlightBackground".into(), format!("{}80", p.surface.hex()).into());
    out.insert("editor.findMatchBackground".into(), format!("{}66", p.accent.hex()).into());
    out.insert("editor.findMatchHighlightBackground".into(), format!("{}33", p.accent.hex()).into());
    out.insert("editor.selectionHighlightBackground".into(), format!("{}80", p.selection.hex()).into());
    out.insert("diffEditor.insertedTextBackground".into(), format!("{}33", p.success.hex()).into());
    out.insert("diffEditor.removedTextBackground".into(), format!("{}33", p.error.hex()).into());
    out.into()
}

fn code(p: &Palette) -> Value {
    let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
    let rule = |scope: &[&str], c: Rgb| json!({"scope": scope, "settings": {"foreground": c.hex()}});
    json!({
        "comments": p.muted.hex(), "strings": green.hex(), "keywords": magenta.hex(),
        "numbers": yellow.hex(), "types": cyan.hex(), "functions": blue.hex(), "variables": p.text.hex(),
        "textMateRules": [
            rule(&["keyword", "storage", "storage.type", "storage.modifier", "keyword.control"], magenta),
            rule(&["constant.language", "constant.character", "variable.other.constant"], yellow),
            rule(&["entity.name.tag", "variable.language", "constant.character.escape"], red),
            rule(&["entity.other.attribute-name", "support.type.property-name"], blue),
            rule(&["keyword.operator", "punctuation"], p.text),
            rule(&["markup.heading", "entity.name.section"], p.accent),
        ],
    })
}

impl Code {
    /// The main settings, then those of every extra profile that has its own and can be read.
    fn files(&self, sys: &dyn System) -> Vec<PathBuf> {
        let user = sys.home().join("Library/Application Support").join(self.folder).join("User");
        let profiles = std::fs::read_dir(user.join("profiles")).into_iter().flatten().flatten();
        let mut extra: Vec<PathBuf> = profiles.map(|p| p.path().join("settings.json")).collect();
        extra.retain(|path| {
            let setting = Resource::Json { path: path.clone(), keys: vec!["workbench.colorTheme".into()] };
            path.is_file() && setting.read(sys).is_ok()
        });
        extra.sort();
        extra.insert(0, user.join("settings.json"));
        extra
    }

    /// The built-in themes lost the word "Default" in newer versions. Those still take the older
    /// name, but then change the setting themselves, and undo would see that as the person's edit.
    fn themes(&self, sys: &dyn System) -> (&'static str, &'static str) {
        let list = "Contents/Resources/app/extensions/theme-defaults/package.json";
        let list = sys.app(self.bundle).and_then(|app| std::fs::read_to_string(app.path.join(list)).ok());
        if list.is_some_and(|text| text.contains("\"Default Dark Modern\"")) {
            ("Default Light Modern", "Default Dark Modern")
        } else {
            ("Light Modern", "Dark Modern")
        }
    }
}

impl Adapter for Code {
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
        Some(Target::Ready("Window and code colors".into()))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let (light, dark) = self.themes(sys);
        let scopes = ["[Default Light Modern][Light Modern]", "[Default Dark Modern][Dark Modern]"];
        let current = if choice.look == Look::Light { light } else { dark };
        let mut settings = vec![
            (vec!["workbench.colorTheme"], current.into()),
            (vec!["window.autoDetectColorScheme"], choice.auto.into()),
            (vec!["workbench.preferredLightColorTheme"], light.into()),
            (vec!["workbench.preferredDarkColorTheme"], dark.into()),
        ];
        for (scope, p) in scopes.into_iter().zip([&choice.light, &choice.dark]) {
            settings.push((vec!["workbench.colorCustomizations", scope], window(p)));
            settings.push((vec!["editor.tokenColorCustomizations", scope], code(p)));
        }
        let mut out = Vec::new();
        for path in self.files(sys) {
            for (keys, value) in &settings {
                let keys = keys.iter().map(|k| k.to_string()).collect();
                out.push((Resource::Json { path: path.clone(), keys }, value.to_string().into()));
            }
        }
        Ok(out)
    }
}
