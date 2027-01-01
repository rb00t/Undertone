#![allow(dead_code)]
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use undertone_core::*;
use undertone_palette::*;

type Prefs = BTreeMap<(String, String), plist::Value>;

/// A pretend Mac in a temporary folder.
pub struct Fake {
    pub dir: tempfile::TempDir,
    pub prefs: Mutex<Prefs>,
    pub mac: Mutex<BTreeMap<MacSetting, Value>>,
    pub apps: Mutex<HashSet<&'static str>>,
    pub running: Mutex<HashSet<&'static str>>,
    pub log: Mutex<Vec<String>>,
    pub broken: Mutex<Option<MacSetting>>,
    pub ignored: Mutex<Option<MacSetting>>,
}

pub const APPS: [&str; 25] = [
    "com.mitchellh.ghostty",
    "com.apple.Terminal",
    "com.apple.dt.Xcode",
    "net.kovidgoyal.calibre",
    "org.qbittorrent.qBittorrent",
    "net.cozic.joplin-desktop",
    "ai.opencode.desktop",
    "com.google.Chrome",
    "com.brave.Browser",
    "net.imput.helium",
    "com.vivaldi.Vivaldi",
    "org.mozilla.firefox",
    "app.zen-browser.zen",
    "com.googlecode.iterm2",
    "net.kovidgoyal.kitty",
    "com.github.wez.wezterm",
    "org.alacritty",
    "com.microsoft.VSCode",
    "com.todesktop.230313mzl4w4u92",
    "com.vscodium",
    "dev.zed.Zed",
    "com.sublimetext.4",
    "md.obsidian",
    "abnerworks.Typora",
    "com.obsproject.obs-studio",
];

pub const CHROME: &str = "Library/Application Support/Google/Chrome";
pub const BRAVE: &str = "Library/Application Support/BraveSoftware/Brave-Browser";
pub const HELIUM: &str = "Library/Application Support/net.imput.helium";

impl Fake {
    pub fn empty() -> Arc<Fake> {
        Arc::new(Fake {
            dir: tempfile::tempdir().unwrap(),
            prefs: Default::default(),
            mac: Mutex::new([(MacSetting::Appearance, json!({"dark": false, "auto": true}))].into()),
            apps: Default::default(),
            running: Default::default(),
            log: Default::default(),
            broken: Default::default(),
            ignored: Default::default(),
        })
    }

    /// Every supported app installed, with settings a real person might have.
    pub fn full() -> Arc<Fake> {
        let f = Fake::empty();
        f.apps.lock().unwrap().extend(APPS);
        f.put(
            "Library/Application Support/com.mitchellh.ghostty/config.ghostty",
            "font-size = 14\nconfig-file = ?\"scene.conf\"",
        );
        f.put(".tmux.conf", "set -g mouse on\n");
        f.put(".config/opencode/cli.json", "{\n  // my settings\n  \"cursor\": {\"blink\": true},\n  \"theme\": { \"name\": \"gruvbox\",  \"mode\": \"system\" },\n  \"tabs\": []\n}\n");
        f.put("Library/Preferences/calibre/gui.json", "{\n  \"a\": {\"__class__\": \"bytearray\", \"__value__\": \"AdnQ\"},\n  \"ui_style\": \"system\"\n}");
        f.put(
            ".config/qBittorrent/qBittorrent.ini",
            "[Core]\nAutoDelete=Never\n\n[Preferences]\nGeneral\\Locale=en\n\n[RSS]\nx=1\n",
        );
        f.put(&format!("{CHROME}/Default/Preferences"), r#"{"browser":{"theme":{"color_scheme2":1,"user_color2":-123}},"extensions":{"theme":{"id":"user_color_theme_id"}},"z":[1]}"#);
        f.put(
            &format!("{CHROME}/Profile 1/Preferences"),
            r#"{"extensions":{"alerts":{}},"browser":{"x":1}}"#,
        );
        f.put(&format!("{CHROME}/System Profile/Preferences"), "{}");
        f.put(
            &format!("{BRAVE}/Default/Preferences"),
            r#"{"browser":{"theme":{"a":1}},"extensions":{"theme":{"b":2}}}"#,
        );
        f.put(
            &format!("{HELIUM}/Default/Preferences"),
            r#"{"browser":{"theme":{"color_scheme2":0}},"extensions":{"theme":{"id":"","pack":""}}}"#,
        );
        f.put(".config/joplin-desktop/userstyle.css", "body { font-size: 15px }");
        const SUPPORT: &str = "Library/Application Support";
        f.put(
            &format!("{SUPPORT}/Vivaldi/Default/Preferences"),
            r##"{"vivaldi":{"themes":{"user":[{"id":"mine"}],"current":"mine"}},"x":1}"##,
        );
        for browser in ["Firefox", "zen"] {
            f.put(
                &format!("{SUPPORT}/{browser}/profiles.ini"),
                "[Profile0]\nName=default\nIsRelative=1\nPath=Profiles/a.default\n\n[Profile1]\nPath=Profiles/gone\n",
            );
            f.put(&format!("{SUPPORT}/{browser}/Profiles/a.default/prefs.js"), "user_pref(\"a\", 1);\n");
        }
        f.put(&format!("{SUPPORT}/Firefox/Profiles/a.default/user.js"), "user_pref(\"mine\", true);");
        f.put(".config/kitty/kitty.conf", "font_size 13\n");
        f.put(".config/kitty/dark-theme.auto.conf", "background #000000\n");
        f.put(
            ".config/alacritty/alacritty.toml",
            "# mine\n[general]\nimport = [ \"~/a.toml\" ] # theme\n\n[font]\nsize = 13.0\n",
        );
        f.put(".zshrc", "alias ll='ls -l'\n");
        f.put(".config/bat/config", "--style=\"plain\"\n");
        f.put(".config/btop/btop.conf", "#? Config\n\ncolor_theme = \"Default\"\ntruecolor = True\n");
        f.put(
            &format!("{SUPPORT}/Code/User/settings.json"),
            "{\n    // mine\n    \"editor.fontSize\": 13,\n    \"workbench.colorCustomizations\": { \"editor.background\": \"#101010\" },\n}\n",
        );
        f.put(
            ".config/zed/settings.json",
            "// Zed settings\n{\n  \"theme\": \"One Dark\",\n  \"vim_mode\": true,\n}\n",
        );
        f.put(
            &format!("{SUPPORT}/Sublime Text/Packages/User/Preferences.sublime-settings"),
            "{\n\t\"font_size\": 12,\n}\n",
        );
        let vaults = json!({"vaults": {"a": {"path": f.path("Notes")}, "b": {"path": f.path("Gone")}}});
        f.put(&format!("{SUPPORT}/obsidian/obsidian.json"), &vaults.to_string());
        f.put("Notes/.obsidian/appearance.json", "{\n  \"enabledCssSnippets\": [\n    \"mine\"\n  ]\n}");
        f.put(
            &format!("{SUPPORT}/obs-studio/user.ini"),
            "[General]\nFirstRun=true\n\n[Appearance]\nTheme=com.obsproject.Yami\n",
        );
        f.put("Xcode.app/Contents/SharedFrameworks/DVTUserInterfaceKit.framework/Versions/A/Resources/FontAndColorThemes/Default (Light).xccolortheme", XCODE);
        f.put("Xcode.app/Contents/SharedFrameworks/DVTUserInterfaceKit.framework/Versions/A/Resources/FontAndColorThemes/Default (Dark).xccolortheme", XCODE);
        let mut mine = plist::Dictionary::new();
        mine.insert("name".into(), "Mine".into());
        mine.insert("Font".into(), plist::Value::Data(vec![1, 2, 3]));
        let mut all = plist::Dictionary::new();
        all.insert("Mine".into(), mine.into());
        let mut prefs = f.prefs.lock().unwrap();
        prefs.insert(("com.apple.Terminal".into(), "Window Settings".into()), all.into());
        prefs.insert(("com.apple.Terminal".into(), "Default Window Settings".into()), "Mine".into());
        prefs.insert(("com.googlecode.iterm2".into(), "Default Bookmark Guid".into()), "MY-GUID".into());
        drop(prefs);
        f
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn put(&self, name: &str, text: &str) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn text(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }

    /// Everything outside Undertone's own folder, for before and after comparisons.
    pub fn snapshot(&self) -> (BTreeMap<PathBuf, Vec<u8>>, Prefs, BTreeMap<MacSetting, Value>) {
        let mut files = BTreeMap::new();
        let mut folders = vec![self.dir.path().to_path_buf()];
        while let Some(folder) = folders.pop() {
            for e in fs::read_dir(folder).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    if !path.ends_with("Application Support/Undertone") {
                        folders.push(path);
                    }
                } else {
                    files.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        (files, self.prefs.lock().unwrap().clone(), self.mac.lock().unwrap().clone())
    }
}

const XCODE: &str = r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>DVTSourceTextBackground</key><string>1 1 1 1</string><key>DVTLineSpacing</key><real>1.1</real>
<key>DVTSourceTextSyntaxFonts</key><dict><key>xcode.syntax.plain</key><string>SFMono-Regular - 12.0</string></dict>
<key>DVTSourceTextSyntaxColors</key><dict><key>xcode.syntax.plain</key><string>0 0 0 1</string><key>xcode.syntax.keyword</key><string>0 0 0 1</string></dict>
</dict></plist>"#;

impl System for Fake {
    fn home(&self) -> &Path {
        self.dir.path()
    }
    fn pref(&self, domain: &str, key: &str) -> Result<Option<plist::Value>> {
        Ok(self.prefs.lock().unwrap().get(&(domain.into(), key.into())).cloned())
    }
    fn set_pref(&self, domain: &str, key: &str, value: Option<&plist::Value>) -> Result<()> {
        let id = (domain.to_string(), key.to_string());
        let mut prefs = self.prefs.lock().unwrap();
        match value {
            Some(v) => prefs.insert(id, v.clone()),
            None => prefs.remove(&id),
        };
        Ok(())
    }
    fn mac(&self, setting: MacSetting) -> Result<Option<Value>> {
        Ok(self.mac.lock().unwrap().get(&setting).cloned())
    }
    fn set_mac(&self, setting: MacSetting, value: Option<&Value>) -> Result<()> {
        if *self.broken.lock().unwrap() == Some(setting) {
            return Err("macOS said no".into());
        }
        if *self.ignored.lock().unwrap() == Some(setting) {
            return Ok(());
        }
        let mut mac = self.mac.lock().unwrap();
        match value {
            Some(v) => mac.insert(setting, v.clone()),
            None => mac.remove(&setting),
        };
        Ok(())
    }
    fn archive_color(&self, c: Rgb) -> Result<Vec<u8>> {
        Ok(vec![c.0, c.1, c.2])
    }
    fn app(&self, id: &str) -> Option<AppInfo> {
        self.apps.lock().unwrap().get(id).map(|id| AppInfo {
            path: self.path("Xcode.app"),
            version: if id.contains("obs-studio") { "33.0.3" } else { "1.4.0" }.into(),
            running: self.running.lock().unwrap().contains(id),
        })
    }
    fn tool(&self, name: &str) -> Option<PathBuf> {
        (!self.apps.lock().unwrap().is_empty()).then(|| PathBuf::from(name))
    }
    fn run(&self, program: &Path, args: &[&str]) -> Result<()> {
        self.log.lock().unwrap().push(format!("{} {}", program.display(), args.join(" ")));
        Ok(())
    }
    fn signal(&self, id: &str, signal: i32) -> Result<()> {
        self.log.lock().unwrap().push(format!("signal {id} {signal}"));
        Ok(())
    }
}

pub fn choice(color: Rgb, look: Look) -> Choice {
    let w = analyze(&[color]).unwrap();
    Choice {
        light: generate(&w, Style::Faithful, Look::Light),
        dark: generate(&w, Style::Faithful, Look::Dark),
        look,
        auto: false,
    }
}

pub fn ids(e: &Engine) -> Vec<&'static str> {
    e.items().iter().map(|i| i.id).collect()
}
